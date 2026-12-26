//! Changes of the sets of many players, also of those who are away: each is noted once, has a number,
//! and is done for each player when they are here. What it has replaced stays with them for a while, so
//! that it can be taken back.

use std::sync::Arc;

#[cfg(test)]
use super::Item;
use super::dress::{Body, Drawers, Seat, Unread, mend};
use super::set::{DAMAGED, LEFT, Part, put_whose, read_last, read_whose};
use super::{Bytes, Field, NotRead, Record, value};
use crate::group::{Mode, Owner, Share, Shares, Whose};

/// How long a change can be taken back, in seconds.
pub const UNDO: u64 = 24 * 60 * 60;
/// So many changes can be taken back for each player. The oldest goes first.
const MOST: usize = 16;

/// A change that is noted.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Its number. A later one has a higher one, also after the list was lost.
    pub number: u64,
    /// When it was noted, in seconds since 1970.
    pub made: u64,
    /// Whom it concerns.
    pub who: Who,
    /// What becomes of their sets.
    pub what: What,
    /// Whether everybody of these players has it.
    pub is_done: bool,
    /// Whether it belongs to a change of groups, so that it alone cannot be taken back.
    pub is_fixed: bool,
}

/// Whom a change concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    /// Everybody.
    All,
    /// These players.
    These(Vec<u128>),
}

/// What becomes of sets.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// They become empty.
    Clear {
        /// Whose they are; `None` for all.
        of: Option<Vec<Owner>>,
        /// What of them.
        shares: Shares,
        /// Those of these game modes; of all if there is none.
        modes: Vec<Mode>,
    },
    /// They become as another one of the same player is.
    Copy {
        /// Whose is copied.
        from: Owner,
        /// Whose it becomes, and what of it.
        to: Vec<(Owner, Shares)>,
        /// The same.
        modes: Vec<Mode>,
    },
    /// They become as those of somebody else were.
    Put(Arc<Sets>),
    /// An earlier change is taken back.
    Undo(u64),
}

/// Sets as they were read from somebody.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sets(Vec<(Whose, Vec<Part>)>);

/// What a change has replaced in a set.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    whose: Whose,
    shares: Shares,
    old: Vec<Part>,
    new: Vec<Part>,
}

impl Who {
    /// Whether a player is meant.
    pub fn has(&self, player: u128) -> bool {
        match self {
            Self::All => true,
            Self::These(all) => all.contains(&player),
        }
    }
}

impl What {
    /// Whether it has something to do with the sets of a world or group. `record` is that of the player.
    fn concerns(&self, owner: Owner, record: &Record) -> bool {
        match self {
            Self::Clear { of, .. } => of.as_ref().is_none_or(|all| all.contains(&owner)),
            Self::Copy { from, to, .. } => {
                *from == owner || to.iter().any(|(own, _)| *own == owner)
            }
            Self::Put(sets) => sets.0.iter().any(|(whose, _)| whose.owner == owner),
            Self::Undo(number) => {
                let before = record.before(*number).unwrap_or_default();
                before.iter().any(|piece| piece.whose.owner == owner)
            }
        }
    }
}

impl Sets {
    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// For a file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (whose, parts) in &self.0 {
            put_whose(&mut out, *whose);
            put_parts(&mut out, parts);
        }
        out
    }

    /// From a file.
    pub fn read(bytes: &[u8]) -> Result<Self, NotRead> {
        let (mut from, mut all) = (Bytes(bytes), Vec::new());
        while !from.0.is_empty() {
            all.push((read_whose(&mut from)?, read_parts(&mut from)?));
        }
        Ok(Self(all))
    }
}

/// Whether something in a set belongs to these shares. What was left over goes with the inventory, and
/// what a later version has added with everything.
fn is_of(shares: Shares, code: u8) -> bool {
    if shares == Shares::ALL {
        return true;
    }
    match code & !DAMAGED {
        LEFT => shares.has(Share::InventoryContents),
        code => Share::numbered(code).is_some_and(|share| shares.has(share)),
    }
}

fn is_whole(code: u8) -> bool {
    code & DAMAGED == 0
}

fn is_mode(modes: &[Mode], whose: Whose) -> bool {
    modes.is_empty() || whose.mode.is_some_and(|mode| modes.contains(&mode))
}

const LAST: u8 = Share::LastLocation as u8;

impl Drawers<'_> {
    /// All sets there are.
    fn whose(&self) -> Vec<Whose> {
        let mut all = self.sets.whose();
        for (whose, _) in self.worn {
            if !all.contains(whose) {
                all.push(*whose);
            }
        }
        all
    }

    /// Everything of a set that can be read.
    fn copy(&self, whose: Whose) -> Vec<Part> {
        let mut parts = self.sets.parts(whose, is_whole);
        let last = self.record.last_bytes(whose.owner);
        parts.extend(last.map(|bytes| (LAST, bytes)));
        parts
    }

    /// Puts these into a set for all it has of these shares.
    fn swap(&mut self, whose: Whose, shares: Shares, new: &[Part]) -> Vec<Part> {
        let own: Vec<_> = new.iter().filter(|(code, _)| *code != LAST).collect();
        let own: Vec<Part> = own.into_iter().cloned().collect();
        let mut old = self.sets.replace(whose, |code| is_of(shares, code), &own);
        if shares.has(Share::LastLocation) {
            let last = self.record.last_bytes(whose.owner);
            old.extend(last.map(|bytes| (LAST, bytes)));
            let new = new.iter().find(|(code, _)| *code == LAST);
            let new = new.and_then(|(_, bytes)| read_last(&mut Bytes(bytes)).ok());
            let new = new.map(|(_, place)| place);
            self.record.set_last_location(whose.owner, new.as_ref());
        }
        old
    }

    /// The same, and notes it. A set for all game modes takes the place of those of each.
    fn lay(&mut self, whose: Whose, shares: Shares, new: Vec<Part>, pieces: &mut Vec<Piece>) {
        if whose.mode.is_none() {
            for other in self.whose() {
                if other.owner == whose.owner && other.mode.is_some() {
                    self.lay_one(other, shares - LAST_ONLY, Vec::new(), pieces);
                }
            }
        }
        self.lay_one(whose, shares, new, pieces);
    }

    fn lay_one(&mut self, whose: Whose, shares: Shares, new: Vec<Part>, pieces: &mut Vec<Piece>) {
        let mut new: Vec<_> = new
            .into_iter()
            .filter(|(code, _)| is_of(shares, *code))
            .collect();
        if whose.mode.is_some() {
            // Or that from before game modes had sets of their own would be taken for it.
            let common = Whose {
                mode: None,
                ..whose
            };
            let is_missing = |code: u8| {
                code < LEFT && is_of(shares, code) && !new.iter().any(|(own, _)| *own == code)
            };
            let missing = self.sets.parts(common, is_missing).into_iter();
            let missing: Vec<Part> = missing.map(|(code, _)| (code, Box::default())).collect();
            new.extend(missing);
        }
        let old = self.swap(whose, shares, &new);
        if old != new {
            pieces.push(Piece {
                whose,
                shares,
                old,
                new,
            });
        }
    }

    fn apply(&mut self, change: &Change) {
        let mut pieces = Vec::new();
        match &change.what {
            What::Clear { of, shares, modes } => {
                let is_own = |owner: Owner| of.as_ref().is_none_or(|all| all.contains(&owner));
                let mut all = self.whose();
                for common in all.clone().iter().filter(|whose| whose.mode.is_none()) {
                    for mode in modes {
                        let own = Whose {
                            mode: Some(*mode),
                            ..*common
                        };
                        if !all.contains(&own) {
                            all.push(own);
                        }
                    }
                }
                for whose in all {
                    if is_own(whose.owner) && is_mode(modes, whose) {
                        self.lay_one(whose, *shares - LAST_ONLY, Vec::new(), &mut pieces);
                    }
                }
                if shares.has(Share::LastLocation) && modes.is_empty() {
                    for (owner, _) in self.record.last_locations() {
                        if is_own(owner) {
                            let whose = Whose { owner, mode: None };
                            self.lay_one(whose, LAST_ONLY, Vec::new(), &mut pieces);
                        }
                    }
                }
            }
            What::Copy { from, to, modes } => {
                let sources: Vec<_> = if modes.is_empty() {
                    let all = self.whose().into_iter();
                    all.filter(|whose| whose.owner == *from).collect()
                } else {
                    let own = modes.iter().map(|mode| Whose {
                        owner: *from,
                        mode: Some(*mode),
                    });
                    own.collect()
                };
                for source in sources {
                    let parts = self.copy(source);
                    for (owner, shares) in to.iter().filter(|(owner, _)| owner != from) {
                        let whose = Whose {
                            owner: *owner,
                            ..source
                        };
                        let parts = parts.iter().map(|(code, bytes)| {
                            // The last location says whose it is.
                            let bytes = match code {
                                &LAST => Record::last_for(*owner, bytes),
                                _ => bytes.clone(),
                            };
                            (*code, bytes)
                        });
                        self.lay(whose, *shares, parts.collect(), &mut pieces);
                    }
                }
            }
            What::Put(sets) => {
                for (whose, parts) in &sets.0 {
                    self.lay(*whose, Shares::ALL, parts.clone(), &mut pieces);
                }
            }
            What::Undo(number) => {
                let before = self.record.before(*number).unwrap_or_default();
                for piece in before.into_iter().rev() {
                    let now = self.swap(piece.whose, piece.shares, &piece.old);
                    // Whatever they have got since then stays theirs.
                    for bytes in value::more(&items(&now), &items(&piece.new)) {
                        self.sets.put_left(piece.whose, bytes);
                    }
                }
                self.record.forget_before(*number);
                return;
            }
        }
        if !pieces.is_empty() {
            self.record.keep_before(change, &pieces);
        }
    }
}

const LAST_ONLY: Shares = Shares::of(&[Share::LastLocation]);

/// The items in it, as they are stored.
fn items(parts: &[Part]) -> Vec<&[u8]> {
    let is_items = |code: u8| {
        code == LEFT || Share::numbered(code).is_some_and(|share| value::slots(share).is_some())
    };
    let own = parts
        .iter()
        .filter(|(code, bytes)| is_items(*code) && !bytes.is_empty());
    own.map(|(_, bytes)| &**bytes).collect()
}

/// The changes that are not done yet for a player, in their order. One that was taken back meanwhile is
/// left out, together with what takes it back.
pub fn pending<'a>(
    record: &Record,
    player: u128,
    changes: &'a [Arc<Change>],
) -> Vec<&'a Arc<Change>> {
    let done = record.done();
    let first = changes.partition_point(|change| change.number <= done);
    let new = changes.get(first..).unwrap_or_default();
    let is_undone = |number: u64| new.iter().any(|other| other.what == What::Undo(number));
    let is_due = |change: &&Arc<Change>| {
        let is_over = match change.what {
            What::Undo(number) => number > done,
            _ => is_undone(change.number),
        };
        !is_over && change.who.has(player)
    };
    new.iter().filter(is_due).collect()
}

/// Does all changes for a player that are not done yet, as one step. Answers what could not be read, or
/// `None` if there was nothing to do.
pub fn catch_up<B: Body>(
    record: &mut Record,
    (player, now): (u128, u64),
    changes: &[Arc<Change>],
    seat: &Seat<'_>,
    body: &mut B,
) -> Result<Option<Unread>, B::Error> {
    let Some(newest) = changes.last().map(|change| change.number) else {
        return Ok(None);
    };
    if record.done() >= newest {
        return Ok(None);
    }
    let due = pending(record, player, changes);
    let before = record.clone();
    let is_meant = |whose: Whose, _| {
        due.iter()
            .any(|change| change.what.concerns(whose.owner, &before))
    };
    let (unread, ()) = mend(record, seat, is_meant, body, |drawers, _| {
        for change in &due {
            drawers.apply(change);
        }
        drawers.record.set_done(newest);
        drawers.record.prune_before(now);
        Ok(())
    })?;
    Ok(Some(unread))
}

/// Reads sets of somebody, for somebody else. Of `modes` those that are missing are there, but empty.
pub fn gather<B: Body>(
    record: &Record,
    of: Option<&[Owner]>,
    modes: &[Mode],
    seat: &Seat<'_>,
    body: &mut B,
) -> Result<Sets, B::Error> {
    let is_own = |owner: Owner| of.is_none_or(|all| all.contains(&owner));
    // Read as if they were put away, and nothing is written.
    let mut copy = record.clone();
    let mut reading = Reading(body);
    let is_meant = |whose: Whose, _| is_own(whose.owner) && is_mode(modes, whose);
    let (_, sets) = mend(&mut copy, seat, is_meant, &mut reading, |drawers, _| {
        let mut all = Vec::new();
        let mut owners = Vec::new();
        for whose in drawers.whose() {
            if is_own(whose.owner) && is_mode(modes, whose) {
                all.push((whose, drawers.copy(whose)));
            }
            if is_own(whose.owner) && !owners.contains(&whose.owner) {
                owners.push(whose.owner);
            }
        }
        for owner in of.unwrap_or(&owners) {
            for mode in modes {
                let whose = Whose {
                    owner: *owner,
                    mode: Some(*mode),
                };
                if !all.iter().any(|(own, _)| *own == whose) {
                    all.push((whose, Vec::new()));
                }
            }
        }
        Ok(Sets(all))
    })?;
    Ok(sets)
}

/// A player who is only read.
pub(super) struct Reading<'a, B>(pub &'a mut B);

impl<B: Body> super::Stacks for Reading<'_, B> {
    type Stack = B::Stack;
    type Error = B::Error;

    fn version(&self) -> i32 {
        self.0.version()
    }

    fn form(&mut self, stack: &B::Stack) -> Result<super::Form, B::Error> {
        self.0.form(stack)
    }

    fn stack(&mut self, version: i32, form: &super::Form) -> Option<B::Stack> {
        self.0.stack(version, form)
    }

    fn most(&self, stack: &B::Stack) -> u32 {
        self.0.most(stack)
    }

    fn is_same(&self, one: &B::Stack, other: &B::Stack) -> bool {
        self.0.is_same(one, other)
    }
}

impl<B: Body> Body for Reading<'_, B> {
    fn close(&mut self) -> Result<Vec<super::Item<B::Stack>>, B::Error> {
        Ok(Vec::new())
    }

    fn read(&mut self, shares: Shares) -> Result<super::Worn<B::Stack>, B::Error> {
        self.0.read(shares)
    }

    fn write(&mut self, _: &super::Outfit<B::Stack>) -> Result<(), B::Error> {
        Ok(())
    }

    fn note(&mut self, _: &Record) -> Result<(), B::Error> {
        Ok(())
    }
}

impl Record {
    /// The number of the last change that is done for this player.
    pub fn done(&self) -> u64 {
        let done = self.first(Field::DONE, |from| from.array().map(u64::from_le_bytes));
        done.unwrap_or(0)
    }

    /// Notes that all changes up to this one are done.
    pub fn set_done(&mut self, number: u64) {
        self.set(Field::DONE, Some(number.to_le_bytes().to_vec()));
    }

    /// The numbers of the changes that can be taken back.
    pub fn undoable(&self) -> Vec<u64> {
        let all = self.all(Field::BEFORE, read_before);
        all.map(|(number, ..)| number).collect()
    }

    /// The items in what changes have replaced. They are nobody's as long as nothing is taken back.
    pub fn replaced_items(&self) -> Vec<value::Stored> {
        let all = self.all(Field::BEFORE, read_before);
        let pieces = all.flat_map(|(_, _, pieces)| pieces);
        let stored = pieces.flat_map(|piece| {
            let items = items(&piece.old);
            items
                .into_iter()
                .flat_map(value::stored)
                .collect::<Vec<_>>()
        });
        stored.collect()
    }

    fn before(&self, number: u64) -> Option<Vec<Piece>> {
        let mut all = self.all(Field::BEFORE, read_before);
        all.find_map(|(own, _, pieces)| (own == number).then_some(pieces))
    }

    fn keep_before(&mut self, change: &Change, pieces: &[Piece]) {
        let mut out = change.number.to_le_bytes().to_vec();
        out.extend(change.made.to_le_bytes());
        for piece in pieces {
            put_whose(&mut out, piece.whose);
            out.extend(piece.shares.bits().to_le_bytes());
            put_parts(&mut out, &piece.old);
            put_parts(&mut out, &piece.new);
        }
        self.add(Field::BEFORE, MOST, out);
    }

    fn forget_before(&mut self, number: u64) {
        self.retain(Field::BEFORE, read_before, |(own, ..)| *own != number);
    }

    /// Lets go of what cannot be taken back any more.
    fn prune_before(&mut self, now: u64) {
        let is_open = |made: u64| now <= made.saturating_add(UNDO);
        self.retain(Field::BEFORE, read_before, |(_, made, _)| is_open(*made));
    }

    fn last_bytes(&self, owner: Owner) -> Option<Box<[u8]>> {
        let place = self.last_location(owner)?;
        Some(Self::last_to_bytes(owner, &place).into())
    }

    /// The same place, for another world or group.
    fn last_for(owner: Owner, bytes: &[u8]) -> Box<[u8]> {
        let place = read_last(&mut Bytes(bytes));
        place.map_or_else(
            |NotRead| bytes.into(),
            |(_, place)| Self::last_to_bytes(owner, &place).into(),
        )
    }
}

fn read_before(from: &mut Bytes<'_>) -> Result<(u64, u64, Vec<Piece>), NotRead> {
    let number = u64::from_le_bytes(from.array()?);
    let made = u64::from_le_bytes(from.array()?);
    let mut pieces = Vec::new();
    while !from.0.is_empty() {
        pieces.push(Piece {
            whose: read_whose(from)?,
            shares: Shares::from_bits(u32::from_le_bytes(from.array()?)),
            old: read_parts(from)?,
            new: read_parts(from)?,
        });
    }
    Ok((number, made, pieces))
}

fn put_parts(out: &mut Vec<u8>, parts: &[Part]) {
    let length = |length: usize| u32::try_from(length).unwrap_or(u32::MAX).to_le_bytes();
    out.extend(length(parts.len()));
    for (code, bytes) in parts {
        out.push(*code);
        out.extend(length(bytes.len()));
        out.extend(&**bytes);
    }
}

fn read_parts(from: &mut Bytes<'_>) -> Result<Vec<Part>, NotRead> {
    let mut parts = Vec::new();
    for _ in 0..u32::from_le_bytes(from.array()?) {
        let [code] = from.array()?;
        let length = u32::from_le_bytes(from.array()?);
        let length = usize::try_from(length).map_err(|_| NotRead)?;
        parts.push((code, from.take(length)?.into()));
    }
    Ok(parts)
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
