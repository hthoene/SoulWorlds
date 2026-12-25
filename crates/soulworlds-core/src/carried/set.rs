//! What a player does not carry at the moment: a set for each world and group, and which ones they
//! carry.

use super::{Bytes, Field, LastPlace, NotRead, Now, Record, value};
use crate::group::{Mode, Owner, Share, Shares, Whose};
use crate::world::Identity;

/// Items that have found no room, or that the server did not know. They come back once both is mended.
const LEFT: u8 = 0x7f;
/// Added to the number of a share that could not be read. Nothing touches it any more.
const DAMAGED: u8 = 0x80;
/// So many worlds that are gone are remembered with a set in which there is no item.
const MOST_GONE: usize = 64;
/// So many worlds and groups are remembered with the last location in them.
const MOST_LAST: usize = 256;

/// A set as it is stored. What a later version has added to it stays.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    /// Whose it is.
    pub whose: Whose,
    entries: Vec<(u8, Box<[u8]>)>,
}

impl Set {
    fn read(from: &mut Bytes<'_>) -> Result<Self, NotRead> {
        let whose = read_whose(from)?;
        let mut entries = Vec::new();
        while !from.0.is_empty() {
            let [code] = from.array()?;
            let length = u32::from_le_bytes(from.array()?);
            let length = usize::try_from(length).map_err(|_| NotRead)?;
            entries.push((code, from.take(length)?.into()));
        }
        Ok(Self { whose, entries })
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        put_whose(&mut out, self.whose);
        for (code, bytes) in &self.entries {
            out.push(*code);
            out.extend(u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
            out.extend(&**bytes);
        }
        out
    }

    /// The shares in it that can be read. What is missing is as the game begins.
    pub fn shares(&self) -> Shares {
        let codes = self.entries.iter().map(|(code, _)| *code);
        codes.filter_map(Share::numbered).collect()
    }

    #[cfg(test)]
    pub(super) fn entries(&self) -> impl Iterator<Item = (u8, &[u8])> {
        self.entries.iter().map(|(code, bytes)| (*code, &**bytes))
    }

    fn has_code(&self, code: u8) -> bool {
        self.entries.iter().any(|(own, _)| *own == code)
    }

    fn has_items(&self) -> bool {
        let is_items = |code: u8| {
            code >= LEFT || Share::numbered(code).is_none_or(|share| value::slots(share).is_some())
        };
        self.entries.iter().any(|(code, _)| is_items(*code))
    }
}

impl Record {
    /// Which sets the player carries, each with its shares.
    pub fn wears(&self) -> Vec<(Whose, Shares)> {
        self.first(Field::WEARS, |from| {
            let mut all = Vec::new();
            while !from.0.is_empty() {
                let whose = read_whose(from)?;
                all.push((whose, Shares::from_bits(u32::from_le_bytes(from.array()?))));
            }
            Ok(all)
        })
        .unwrap_or_default()
    }

    pub(super) fn set_wears(&mut self, wears: &[(Whose, Shares)]) {
        let mut out = Vec::new();
        for (whose, shares) in wears.iter().filter(|(_, shares)| !shares.is_empty()) {
            put_whose(&mut out, *whose);
            out.extend(shares.bits().to_le_bytes());
        }
        self.set(Field::WEARS, (!out.is_empty()).then_some(out));
    }

    /// The sets the player does not carry, the newest last.
    pub fn sets(&self) -> impl DoubleEndedIterator<Item = Set> {
        self.all(Field::SET, Set::read)
    }

    /// Each stored item with the version of its form, so that all can be made ready beforehand.
    pub fn stored_items(&self) -> impl Iterator<Item = (i32, value::Form)> {
        let entries = self.sets().flat_map(|set| set.entries);
        let is_items = |code: u8| {
            code == LEFT || Share::numbered(code).is_some_and(|one| value::slots(one).is_some())
        };
        let entries = entries.filter(move |(code, _)| is_items(*code));
        entries.flat_map(|(_, bytes)| value::forms(&bytes))
    }

    /// Puts something away. Nothing that is there already is replaced.
    pub(super) fn put_away(&mut self, whose: Whose, code: u8, bytes: Vec<u8>) {
        let bytes = bytes.into();
        let is_left = matches!(code, LEFT | DAMAGED..);
        let takes = |set: &Set| set.whose == whose && (is_left || !set.has_code(code));
        if let Some((at, mut set)) = self.last_set(takes) {
            set.entries.push((code, bytes));
            self.fields[at].1 = set.to_bytes().into();
        } else {
            let entries = vec![(code, bytes)];
            let set = Set { whose, entries };
            self.fields.push((Field::SET, set.to_bytes().into()));
        }
    }

    pub(super) fn put_share(&mut self, whose: Whose, share: Share, bytes: Vec<u8>) {
        self.put_away(whose, share as u8, bytes);
    }

    pub(super) fn put_damaged(&mut self, whose: Whose, code: u8, bytes: Vec<u8>) {
        self.put_away(whose, code | DAMAGED, bytes);
    }

    pub(super) fn put_left(&mut self, whose: Whose, bytes: Vec<u8>) {
        self.put_away(whose, LEFT, bytes);
    }

    /// Whether any set of this owner has something of a share. Then one that is empty has to be there,
    /// or the other one would be taken for it.
    pub(super) fn has_other(&self, owner: Owner, share: Share) -> bool {
        self.sets()
            .any(|set| set.whose.owner == owner && set.has_code(share as u8))
    }

    /// Takes out what belongs to a set. If game modes have had none of their own until now, or have none
    /// any more, that of the others is taken.
    pub(super) fn take_share(&mut self, whose: Whose, share: Share) -> Option<Vec<u8>> {
        candidates(whose).find_map(|from| self.take(from, share as u8))
    }

    /// All items without a place that belong to a set.
    pub(super) fn take_left(&mut self, whose: Whose) -> Vec<Vec<u8>> {
        let mut left = Vec::new();
        for from in candidates(whose) {
            left.extend(std::iter::from_fn(|| self.take(from, LEFT)));
        }
        left
    }

    fn take(&mut self, whose: Whose, code: u8) -> Option<Vec<u8>> {
        let (at, mut set) = self.last_set(|set| set.whose == whose && set.has_code(code))?;
        let entry = set.entries.iter().position(|(own, _)| *own == code)?;
        let (_, bytes) = set.entries.remove(entry);
        if set.entries.is_empty() {
            self.fields.remove(at);
        } else {
            self.fields[at].1 = set.to_bytes().into();
        }
        Some(bytes.into())
    }

    fn last_set(&self, is_it: impl Fn(&Set) -> bool) -> Option<(usize, Set)> {
        let sets = self.fields.iter().enumerate().rev();
        let mut sets = sets.filter(|(_, (field, _))| *field == Field::SET);
        sets.find_map(|(at, (_, bytes))| {
            let set = Set::read(&mut Bytes(bytes)).ok()?;
            is_it(&set).then_some((at, set))
        })
    }

    /// Lets go of the oldest sets of worlds that are gone, if there are many. Never one with items.
    pub(super) fn forget_gone(&mut self, now: &Now<'_>) {
        let sets = self.fields.iter().filter(|(field, _)| *field == Field::SET);
        let count = sets.count();
        if count <= MOST_GONE {
            return;
        }
        let mut more = count - MOST_GONE;
        let is_there = |identity: Identity| {
            let mut worlds = now.view.worlds().iter();
            worlds.any(|world| world.entry.identity == Some(identity))
        };
        self.fields.retain(|(field, bytes)| {
            if *field != Field::SET || more == 0 {
                return true;
            }
            let Ok(set) = Set::read(&mut Bytes(bytes)) else {
                return true;
            };
            let is_gone = matches!(set.whose.owner, Owner::World(one) if !is_there(one));
            let stays = !is_gone || set.has_items();
            more -= usize::from(!stays);
            stays
        });
    }

    /// Where the player was last in a world or group.
    pub fn last_location(&self, owner: Owner) -> Option<LastPlace> {
        let mut all = self.all(Field::LAST, read_last);
        all.find_map(|(own, place)| (own == owner).then_some(place))
    }

    /// Notes it, or forgets it.
    pub fn set_last_location(&mut self, owner: Owner, place: Option<&LastPlace>) {
        self.retain(Field::LAST, read_last, |(own, _)| *own != owner);
        if let Some(place) = place {
            let mut bytes = Vec::new();
            put_owner(&mut bytes, owner);
            bytes.extend(place.to_bytes());
            self.add(Field::LAST, MOST_LAST, bytes);
        }
    }
}

/// The sets that can be meant, the best one first.
fn candidates(whose: Whose) -> impl Iterator<Item = Whose> {
    let others = Mode::BY_WORTH.iter().map(|mode| Some(*mode));
    let others = others.filter(move |_| whose.mode.is_none());
    let none = whose.mode.map(|_| None);
    let modes = std::iter::once(whose.mode).chain(none).chain(others);
    modes.map(move |mode| Whose { mode, ..whose })
}

fn read_last(from: &mut Bytes<'_>) -> Result<(Owner, LastPlace), NotRead> {
    Ok((read_owner(from)?, LastPlace::read(from)?))
}

fn read_owner(from: &mut Bytes<'_>) -> Result<Owner, NotRead> {
    let [kind] = from.array()?;
    let number = u128::from_le_bytes(from.array()?);
    match kind {
        0 => Ok(Owner::World(Identity(number))),
        1 => number.try_into().map(Owner::Group).map_err(|_| NotRead),
        _ => Err(NotRead),
    }
}

fn put_owner(out: &mut Vec<u8>, owner: Owner) {
    let (kind, number) = match owner {
        Owner::World(Identity(number)) => (0, number),
        Owner::Group(number) => (1, number.into()),
    };
    out.push(kind);
    out.extend(number.to_le_bytes());
}

/// The number for no game mode.
const NO_MODE: u8 = u8::MAX;

fn read_whose(from: &mut Bytes<'_>) -> Result<Whose, NotRead> {
    let owner = read_owner(from)?;
    let [mode] = from.array()?;
    let mode = (mode != NO_MODE).then_some(Mode(mode));
    Ok(Whose { owner, mode })
}

fn put_whose(out: &mut Vec<u8>, whose: Whose) {
    put_owner(out, whose.owner);
    out.push(whose.mode.map_or(NO_MODE, |mode| mode.0));
}
