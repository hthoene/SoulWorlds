//! What a player does not carry at the moment: a set for each world and group, and which ones they
//! carry.

use std::sync::Arc;

use super::{Bytes, Entry, Field, LastPlace, NotRead, Now, Record, value};
use crate::group::{Mode, Owner, Share, Shares, Whose};
use crate::world::Identity;

/// Items that have found no room, or that the server did not know. They come back once both is mended.
pub(super) const LEFT: u8 = 0x7f;
/// Added to the number of a share that could not be read. Nothing touches it any more.
pub(super) const DAMAGED: u8 = 0x80;
/// So many worlds that are gone are remembered with a set in which there is no item.
const MOST_GONE: usize = 64;
/// So many worlds and groups are remembered with the last location in them.
const MOST_LAST: usize = 256;

/// Something in a set by the number of its share, or of what is left over or damaged.
pub(super) type Part = (u8, Box<[u8]>);

/// A set as it is stored. What a later version has added to it stays.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    /// Whose it is.
    pub whose: Whose,
    entries: Vec<Part>,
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

    #[cfg(test)]
    pub(crate) fn wear(&mut self, wears: &[(Whose, Shares)]) {
        self.set_wears(wears);
    }

    /// The sets the player does not carry, the newest last.
    pub fn sets(&self) -> impl DoubleEndedIterator<Item = Set> {
        self.all(Field::SET, Set::read)
    }

    /// All items the player does not carry.
    pub fn stored_items(&self) -> impl Iterator<Item = value::Stored> {
        let entries = self.sets().flat_map(|set| set.entries);
        let is_items = |code: u8| {
            code == LEFT || Share::numbered(code).is_some_and(|one| value::slots(one).is_some())
        };
        let entries = entries.filter(move |(code, _)| is_items(*code));
        entries.flat_map(|(_, bytes)| value::stored(&bytes))
    }

    /// Takes the sets out for a change, so that each is read and written only once.
    pub(super) fn open_sets(&mut self) -> Sets {
        let is_set = |(field, _): &mut Entry| *field == Field::SET;
        let taken = self.fields.extract_if(.., is_set);
        Sets(
            taken
                .map(|(_, bytes)| Set::read(&mut Bytes(&bytes)).map_err(|NotRead| bytes))
                .collect(),
        )
    }

    /// Puts them back.
    pub(super) fn close_sets(&mut self, sets: Sets) {
        let bytes = sets.0.into_iter().map(|set| match set {
            Ok(set) => set.to_bytes().into(),
            Err(bytes) => bytes,
        });
        self.fields.extend(bytes.map(|bytes| (Field::SET, bytes)));
    }

    /// Where the player was last in a world or group.
    pub fn last_location(&self, owner: Owner) -> Option<LastPlace> {
        let mut all = self.last_locations().into_iter();
        all.find_map(|(own, place)| (own == owner).then_some(place))
    }

    /// All of them.
    pub fn last_locations(&self) -> Vec<(Owner, LastPlace)> {
        self.all(Field::LAST, read_last).collect()
    }

    pub(super) fn last_to_bytes(owner: Owner, place: &LastPlace) -> Vec<u8> {
        let mut bytes = Vec::new();
        put_owner(&mut bytes, owner);
        bytes.extend(place.to_bytes());
        bytes
    }

    /// Notes it, or forgets it.
    pub fn set_last_location(&mut self, owner: Owner, place: Option<&LastPlace>) {
        self.retain(Field::LAST, read_last, |(own, _)| *own != owner);
        if let Some(place) = place {
            let bytes = Self::last_to_bytes(owner, place);
            self.add(Field::LAST, MOST_LAST, bytes);
        }
    }
}

/// The sets of a player while they are changed, the newest last. One that cannot be read stays as it is.
#[derive(Debug)]
pub(super) struct Sets(Vec<Result<Set, Arc<[u8]>>>);

impl Sets {
    /// Puts something away. Nothing that is there already is replaced.
    fn put(&mut self, whose: Whose, code: u8, bytes: Vec<u8>) {
        let entry = (code, bytes.into());
        let is_left = matches!(code, LEFT | DAMAGED..);
        let mut sets = self.0.iter_mut().rev().flatten();
        let set = sets.find(|set| set.whose == whose && (is_left || !set.has_code(code)));
        if let Some(set) = set {
            set.entries.push(entry);
        } else {
            let entries = vec![entry];
            self.0.push(Ok(Set { whose, entries }));
        }
    }

    pub(super) fn put_share(&mut self, whose: Whose, share: Share, bytes: Vec<u8>) {
        self.put(whose, share as u8, bytes);
    }

    pub(super) fn put_damaged(&mut self, whose: Whose, code: u8, bytes: Vec<u8>) {
        self.put(whose, code | DAMAGED, bytes);
    }

    pub(super) fn put_left(&mut self, whose: Whose, bytes: Vec<u8>) {
        self.put(whose, LEFT, bytes);
    }

    /// Whose sets there are, each once.
    pub(super) fn whose(&self) -> Vec<Whose> {
        let mut all = Vec::new();
        for set in self.0.iter().flatten() {
            if !all.contains(&set.whose) {
                all.push(set.whose);
            }
        }
        all
    }

    /// What there is of a set, of the codes that are meant.
    pub(super) fn parts(&self, whose: Whose, is_meant: impl Fn(u8) -> bool) -> Vec<Part> {
        let own = self.0.iter().flatten().filter(|set| set.whose == whose);
        let entries = own.flat_map(|set| &set.entries);
        let entries = entries.filter(|(code, _)| is_meant(*code));
        entries.cloned().collect()
    }

    /// Puts these into a set for all that is there of the codes that are meant. Answers those.
    pub(super) fn replace(
        &mut self,
        whose: Whose,
        is_meant: impl Fn(u8) -> bool,
        new: &[Part],
    ) -> Vec<Part> {
        let mut old = Vec::new();
        for set in self.0.iter_mut().flatten() {
            if set.whose == whose {
                old.extend(set.entries.extract_if(.., |(code, _)| is_meant(*code)));
            }
        }
        for (code, bytes) in new {
            self.put(whose, *code, bytes.to_vec());
        }
        old
    }

    /// Whether any set of this owner has something of a share. Then one that is empty has to be there,
    /// or the other one would be taken for it.
    pub(super) fn has_other(&self, owner: Owner, share: Share) -> bool {
        let mut sets = self.0.iter().flatten();
        sets.any(|set| set.whose.owner == owner && set.has_code(share as u8))
    }

    /// Whether a set has a share, readable or not.
    pub(super) fn has(&self, whose: Whose, share: Share) -> bool {
        let code = share as u8;
        let mut sets = self.0.iter().flatten();
        sets.any(|set| set.whose == whose && (set.has_code(code) || set.has_code(code | DAMAGED)))
    }

    /// Lets go of a share of a set, for another one that takes its place.
    pub(super) fn drop_share(&mut self, whose: Whose, share: Share) {
        while self.take(whose, share as u8).is_some() {}
    }

    /// Puts items away that have no place, unless the very same are there.
    pub(super) fn put_left_once(&mut self, whose: Whose, bytes: &[u8]) {
        let mut sets = self.0.iter().flatten().filter(|set| set.whose == whose);
        let is_there = |set: &Set| {
            let mut entries = set.entries.iter();
            entries.any(|(code, own)| *code == LEFT && **own == *bytes)
        };
        if !sets.any(is_there) {
            self.put_left(whose, bytes.into());
        }
    }

    /// Takes out what belongs to a set. If game modes have had none of their own until now, or have none
    /// any more, that of the others is taken. No bytes stand for a share that is as the game begins,
    /// whatever the others have.
    pub(super) fn take_share(&mut self, whose: Whose, share: Share) -> Option<Vec<u8>> {
        let bytes = candidates(whose).find_map(|from| self.take(from, share as u8));
        bytes.filter(|bytes| !bytes.is_empty())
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
        let mut sets = self.0.iter_mut().rev().flatten();
        sets.find_map(|set| {
            let mut entries = set.entries.iter();
            let at = entries.position(|(own, _)| *own == code && set.whose == whose)?;
            Some(set.entries.remove(at).1.into())
        })
    }

    /// Lets go of those that are empty, and of the oldest of worlds that are gone, if there are many.
    /// Never of one with items.
    pub(super) fn tidy(&mut self, now: &Now<'_>) {
        let is_empty = |set: &Set| set.entries.is_empty();
        self.0.retain(|set| !set.as_ref().is_ok_and(is_empty));
        let mut more = self.0.len().saturating_sub(MOST_GONE);
        let is_there = |identity: Identity| {
            let mut worlds = now.view.worlds().iter();
            worlds.any(|world| world.entry.identity == Some(identity))
        };
        self.0.retain(|set| {
            let Some(set) = set.as_ref().ok().filter(|_| more > 0) else {
                return true;
            };
            let is_gone = matches!(set.whose.owner, Owner::World(one) if !is_there(one));
            let stays = !is_gone || set.has_items();
            more -= usize::from(!stays);
            stays
        });
    }
}

/// The sets that can be meant, the best one first.
pub(super) fn candidates(whose: Whose) -> impl Iterator<Item = Whose> {
    let others = Mode::BY_WORTH.iter().map(|mode| Some(*mode));
    let others = others.filter(move |_| whose.mode.is_none());
    let none = whose.mode.map(|_| None);
    let modes = std::iter::once(whose.mode).chain(none).chain(others);
    modes.map(move |mode| Whose { mode, ..whose })
}

pub(super) fn read_last(from: &mut Bytes<'_>) -> Result<(Owner, LastPlace), NotRead> {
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

pub(super) fn read_whose(from: &mut Bytes<'_>) -> Result<Whose, NotRead> {
    let owner = read_owner(from)?;
    let [mode] = from.array()?;
    let mode = (mode != NO_MODE).then_some(Mode(mode));
    Ok(Whose { owner, mode })
}

pub(super) fn put_whose(out: &mut Vec<u8>, whose: Whose) {
    put_owner(out, whose.owner);
    out.push(whose.mode.map_or(NO_MODE, |mode| mode.0));
}
