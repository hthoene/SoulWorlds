//! The change of sets: what a player carries is put away and what belongs where they are now is put on,
//! as one step.
//!
//! ```mermaid
//! flowchart LR
//!     compare["compare whose sets"] --> read["read the player"] --> record["new record"]
//!     record --> note["note the record"] --> write["write the player"]
//!     write -- refused --> back["both as before"]
//! ```
//!
//! Until the record is noted nothing has changed. What the server refuses afterwards is taken back.

use super::set::Sets;
use super::value::{self, Item, Stacks, Value, fit, is_default, pack, unpack, unpack_items};
use super::{Bed, Bytes, Change, Entry, Field, NotRead, Now, Point, Record, settle};
use crate::group::{Mode, Share, Shares, Wants, Whose};

/// A player in the game.
pub trait Body: Stacks {
    /// Closes an open menu; what lies in it goes back to where the game puts it. Answers what lies on the
    /// pointer (0) and in the own crafting grid (1 to 4). It is gone from there no later than with the
    /// next [`write`](Self::write), unless that puts it back. If this fails, it still lies there.
    fn close(&mut self) -> Result<Vec<Item<Self::Stack>>, Self::Error>;
    /// Reads shares.
    fn read(&mut self, shares: Shares) -> Result<Worn<Self::Stack>, Self::Error>;
    /// Writes them, and what else has changed.
    fn write(&mut self, new: &Outfit<Self::Stack>) -> Result<(), Self::Error>;
    /// Notes the record with the player.
    fn note(&mut self, record: &Record) -> Result<(), Self::Error>;
}

/// Shares with what they are worth.
pub type Worn<S> = Vec<(Share, Value<S>)>;

/// What is put on.
#[derive(Clone, Debug)]
pub struct Outfit<S> {
    /// The shares.
    pub worn: Worn<S>,
    /// What lies in the hands from now on, unless they are left alone.
    pub hands: Option<Vec<Item<S>>>,
    /// The respawn point from now on, unless it stays.
    pub point: Option<Option<Point>>,
}

/// Where somebody is now.
#[derive(Clone, Copy, Debug)]
pub struct Going<'a> {
    /// What belongs there.
    pub wants: &'a Wants,
    /// What belongs into the world they come from. It counts for what nobody has noted yet.
    pub home: &'a Wants,
    /// The game mode until now and from now on, if each has sets of its own.
    pub modes: Option<(Mode, Mode)>,
    /// The worlds of now.
    pub now: &'a Now<'a>,
}

/// Where somebody is whose things are looked at or edited.
#[derive(Clone, Copy, Debug)]
pub struct Seat<'a> {
    /// What belongs into the world they are in. It counts for what nobody has noted yet.
    pub home: &'a Wants,
    /// Their game mode, if each has sets of its own.
    pub mode: Option<Mode>,
    /// The worlds of now.
    pub now: &'a Now<'a>,
}

impl Seat<'_> {
    /// Which sets they carry, also those nobody has noted yet.
    pub fn worn(&self, record: &Record) -> Vec<(Whose, Shares)> {
        let mut worn: Vec<(Whose, Shares)> = Vec::new();
        for (whose, shares) in record.wears() {
            // One from before the setting was changed is that of now, as for a change.
            let mode = self.mode.and(whose.mode.or(self.mode));
            let whose = Whose { mode, ..whose };
            match worn.iter_mut().find(|(own, _)| *own == whose) {
                Some((_, own)) => *own = *own | shares,
                None => worn.push((whose, shares)),
            }
        }
        let noted = worn.iter().fold(Shares::NONE, |all, (_, own)| all | *own);
        for (owner, shares) in self.home.parts() {
            let left = *shares - noted - Shares::of(&[Share::LastLocation]);
            let whose = Whose {
                owner: *owner,
                mode: self.mode,
            };
            if left.is_empty() {
                continue;
            }
            match worn.iter_mut().find(|(own, _)| *own == whose) {
                Some((_, own)) => *own = *own | left,
                None => worn.push((whose, left)),
            }
        }
        worn
    }
}

/// What could not be read. It stays with the player as it was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unread {
    /// Whole shares.
    pub shares: Shares,
    /// Single items.
    pub items: usize,
}

/// One share that changes hands.
struct Swap {
    share: Share,
    from: Whose,
    to: Whose,
}

/// Puts away what does not belong here and puts on what does. The record is noted if it has changed. If
/// something is refused, both are as before.
pub fn dress<B: Body>(
    record: &mut Record,
    going: &Going<'_>,
    body: &mut B,
) -> Result<Unread, B::Error> {
    let before = record.wears();
    let (wears, swaps) = compare(&before, going);
    if swaps.is_empty() {
        if wears != before {
            let mut next = record.clone();
            next.set_wears(&wears);
            body.note(&next)?;
            *record = next;
        }
        return Ok(Unread::default());
    }
    let has_items = swaps.iter().any(|swap| value::slots(swap.share).is_some());
    let hands = has_items.then(|| body.close()).transpose()?;
    let nothing = |_: &mut Drawers<'_>, _: &mut B| Ok(());
    let result = change(
        record,
        going.now,
        (&wears, &swaps),
        hands.as_ref(),
        body,
        nothing,
    );
    if result.is_err() && hands.is_some() {
        let back = Outfit {
            worn: Vec::new(),
            hands,
            point: None,
        };
        // If that is refused as well, nobody can do more.
        let _ = body.write(&back);
    }
    result.map(|(unread, ())| unread)
}

/// Everything of a player that is put away while somebody edits it.
#[derive(Debug)]
pub(super) struct Drawers<'a> {
    /// The sets, with those the player carries as far as they were asked for.
    pub sets: &'a mut Sets,
    /// The record without its sets.
    pub record: &'a mut Record,
    /// Which sets the player carries.
    pub worn: &'a [(Whose, Shares)],
}

/// Lets `edit` change what a player has, wherever they are: for this time, what they carry of what
/// `is_meant` lies in the set it belongs to. All of it is one step, as in [`dress`].
pub(super) fn mend<B: Body, R>(
    record: &mut Record,
    seat: &Seat<'_>,
    is_meant: impl Fn(Whose, Share) -> bool,
    body: &mut B,
    edit: impl FnOnce(&mut Drawers<'_>, &mut B) -> Result<R, B::Error>,
) -> Result<(Unread, R), B::Error> {
    let worn = seat.worn(record);
    let mut swaps = Vec::new();
    for (whose, shares) in &worn {
        let own = shares.iter().filter(|share| is_meant(*whose, *share));
        swaps.extend(own.map(|share| Swap {
            share,
            from: *whose,
            to: *whose,
        }));
    }
    swaps.sort_by_key(|swap| swap.share as u8);
    if swaps.is_empty() {
        let mut next = record.clone();
        let mut sets = next.open_sets();
        let mut drawers = Drawers {
            sets: &mut sets,
            record: &mut next,
            worn: &worn,
        };
        let result = edit(&mut drawers, body)?;
        sets.tidy(seat.now);
        next.close_sets(sets);
        if next != *record {
            body.note(&next)?;
            *record = next;
        }
        return Ok((Unread::default(), result));
    }
    let has_items = swaps.iter().any(|swap| value::slots(swap.share).is_some());
    let hands = has_items.then(|| body.close()).transpose()?;
    let result = change(
        record,
        seat.now,
        (&worn, &swaps),
        hands.as_ref(),
        body,
        edit,
    );
    if result.is_err() && hands.is_some() {
        let back = Outfit {
            worn: Vec::new(),
            hands,
            point: None,
        };
        // The same.
        let _ = body.write(&back);
    }
    result
}

/// The change itself. If something is refused, all but the hands is as before.
fn change<B: Body, R>(
    record: &mut Record,
    now: &Now<'_>,
    (wears, swaps): (&[(Whose, Shares)], &[Swap]),
    hands: Option<&Vec<Item<B::Stack>>>,
    body: &mut B,
    edit: impl FnOnce(&mut Drawers<'_>, &mut B) -> Result<R, B::Error>,
) -> Result<(Unread, R), B::Error> {
    let shares: Shares = swaps.iter().map(|swap| swap.share).collect();
    let old = body.read(shares - Shares::of(&[Share::BedSpawn]))?;
    let takes_hands = shares.has(Share::InventoryContents);

    let mut next = record.clone();
    next.set_wears(wears);
    let mut sets = next.open_sets();
    let to_whom = |share| swaps.iter().find(|swap| swap.share == share);
    for (share, value) in &old {
        if let Some(swap) = to_whom(*share) {
            let lying = hands.filter(|_| *share == Share::InventoryContents);
            put_away(
                &mut sets,
                swap,
                value,
                lying.cloned().unwrap_or_default(),
                body,
            )?;
        }
    }
    let beds = to_whom(Share::BedSpawn);
    let old_point = beds.map(|swap| {
        let point = next.bed().map(|bed| bed.point(bed.world.key.clone()));
        next.put_beds_away(swap.from, &mut sets);
        point
    });
    let mut drawers = Drawers {
        sets: &mut sets,
        record: &mut next,
        worn: wears,
    };
    let result = edit(&mut drawers, body)?;

    let mut unread = Unread::default();
    let mut worn = Vec::with_capacity(old.len());
    // In the order of the numbers, not in that in which the body has told them.
    for swap in swaps.iter().filter(|swap| swap.share != Share::BedSpawn) {
        worn.push((swap.share, put_on(&mut sets, swap, body, &mut unread)));
    }
    for swap in swaps {
        put_back_left(&mut sets, swap, &mut worn, body, &mut unread)?;
    }
    let point = beds.zip(old_point.as_ref()).and_then(|(swap, old)| {
        let new = next.put_beds_on((swap.to, &mut sets), now, &mut unread);
        (new != *old).then_some(new)
    });
    sets.tidy(now);
    next.close_sets(sets);

    body.note(&next)?;
    let new = Outfit {
        worn,
        // Those that belong to nobody's set stay.
        hands: hands.filter(|_| !takes_hands).cloned(),
        point: point.clone(),
    };
    if let Err(why) = body.write(&new) {
        // Whatever of it has worked already is overwritten.
        let back = Outfit {
            worn: old,
            hands: None,
            point: point.and(old_point),
        };
        // If that is refused as well, nobody can do more; the record of before still fits best.
        let _ = body.write(&back);
        let _ = body.note(record);
        return Err(why);
    }
    *record = next;
    Ok((unread, result))
}

/// Which sets are carried from now on, and which shares have to change for it.
fn compare(before: &[(Whose, Shares)], going: &Going<'_>) -> (Vec<(Whose, Shares)>, Vec<Swap>) {
    let mut wears = before.to_vec();
    let mut swaps = Vec::new();
    let as_whose = |owner, mode| Whose { owner, mode };
    let (was, will) = (
        going.modes.map(|modes| modes.0),
        going.modes.map(|modes| modes.1),
    );
    for (owner, shares) in going.wants.parts() {
        let to = as_whose(*owner, will);
        for share in shares.iter().filter(|share| *share != Share::LastLocation) {
            let noted = before.iter().find(|(_, shares)| shares.has(share));
            let from = match noted {
                // One from before the setting was changed is that of now.
                Some((whose, _)) => as_whose(whose.owner, was.and(whose.mode.or(was))),
                None => as_whose(going.home.owner(share).unwrap_or(*owner), was),
            };
            if from != to {
                swaps.push(Swap { share, from, to });
            }
            let one = Shares::of(&[share]);
            for (_, shares) in &mut wears {
                *shares = *shares - one;
            }
            match wears.iter_mut().find(|(whose, _)| *whose == to) {
                Some((_, shares)) => *shares = *shares | one,
                None => wears.push((to, one)),
            }
        }
    }
    wears.retain(|(_, shares)| !shares.is_empty());
    // So that equal ones look equal.
    wears.sort_by_key(|(_, shares)| shares.bits().trailing_zeros());
    swaps.sort_by_key(|swap| swap.share as u8);
    (wears, swaps)
}

/// Puts a share into the set it belongs to.
fn put_away<B: Body>(
    sets: &mut Sets,
    swap: &Swap,
    value: &Value<B::Stack>,
    lying: Vec<Item<B::Stack>>,
    body: &mut B,
) -> Result<(), B::Error> {
    let mut value = value.clone();
    if let (Value::Items(items), Some(slots)) = (&mut value, value::slots(swap.share)) {
        let left = fit(items, slots, lying, body);
        if !left.is_empty() {
            let bytes = pack(&Value::Items(left), body)?;
            sets.put_left(swap.from, bytes);
        }
    }
    if !is_default(swap.share, &value) || sets.has_other(swap.from.owner, swap.share) {
        sets.put_share(swap.from, swap.share, pack(&value, body)?);
    }
    Ok(())
}

/// Takes a share out of its set. One that cannot be read stays there, marked.
fn put_on<B: Body>(
    sets: &mut Sets,
    swap: &Swap,
    body: &mut B,
    unread: &mut Unread,
) -> Value<B::Stack> {
    let Some(bytes) = sets.take_share(swap.to, swap.share) else {
        return value::default(swap.share);
    };
    let Ok((value, rest)) = unpack(swap.share, &bytes, body) else {
        unread.shares = unread.shares | Shares::of(&[swap.share]);
        sets.put_damaged(swap.to, swap.share as u8, bytes);
        return value::default(swap.share);
    };
    if let Some(rest) = rest {
        unread.items += value::stored(&rest).len();
        sets.put_left(swap.to, rest);
    }
    value
}

/// Items of the set that had no place before get one, if there is room now.
fn put_back_left<B: Body>(
    sets: &mut Sets,
    swap: &Swap,
    worn: &mut Worn<B::Stack>,
    body: &mut B,
    unread: &mut Unread,
) -> Result<(), B::Error> {
    // The inventory can hold everything, else the ender chest.
    let has_inventory = worn
        .iter()
        .any(|(share, _)| *share == Share::InventoryContents);
    let slots = match swap.share {
        Share::InventoryContents => value::slots(swap.share),
        Share::EnderChest if !has_inventory => value::slots(swap.share),
        _ => None,
    };
    let Some(slots) = slots else {
        return Ok(());
    };
    let there = worn.iter_mut().find(|(share, _)| *share == swap.share);
    let Some((_, Value::Items(there))) = there else {
        return Ok(());
    };
    for bytes in sets.take_left(swap.to) {
        let Ok((items, rest)) = unpack_items(&bytes, u8::MAX, body) else {
            unread.items += 1;
            sets.put_damaged(swap.to, 0x7f, bytes);
            continue;
        };
        if let Some(rest) = rest {
            sets.put_left(swap.to, rest);
        }
        let left = fit(there, slots, items, body);
        if !left.is_empty() {
            let bytes = pack(&Value::Items(left), body)?;
            sets.put_left(swap.to, bytes);
        }
    }
    Ok(())
}

impl Record {
    /// Moves the respawn points into a set: that of now and those set aside.
    fn put_beds_away(&mut self, whose: Whose, sets: &mut Sets) {
        let mut out = Vec::new();
        self.fields.retain(|(field, bytes)| {
            let is_bed = [Field::BED, Field::KEPT_BED].contains(field);
            if is_bed {
                put_bed(&mut out, *field, bytes);
            }
            !is_bed
        });
        if !out.is_empty() || sets.has_other(whose.owner, Share::BedSpawn) {
            sets.put_share(whose, Share::BedSpawn, out);
        }
    }

    /// The way back. Answers the respawn point there is then.
    fn put_beds_on(
        &mut self,
        (whose, sets): (Whose, &mut Sets),
        now: &Now<'_>,
        unread: &mut Unread,
    ) -> Option<Point> {
        let bytes = sets.take_share(whose, Share::BedSpawn).unwrap_or_default();
        if let Ok(beds) = read_beds(&bytes) {
            self.fields.extend(beds);
        } else {
            unread.shares = unread.shares | Shares::of(&[Share::BedSpawn]);
            sets.put_damaged(whose, Share::BedSpawn as u8, bytes);
        }
        let point = self.bed().map(|bed| bed.point(bed.world.key.clone()));
        match settle(self, point.as_ref(), now) {
            Change::Keep => point,
            Change::Clear => None,
            Change::Set(point) => Some(point),
        }
    }
}

fn put_bed(out: &mut Vec<u8>, field: Field, bytes: &[u8]) {
    out.push(field.0);
    out.extend(u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend(bytes);
}

/// A respawn point as a set has it.
pub(super) fn pack_bed(bed: &Bed) -> Vec<u8> {
    let mut out = Vec::new();
    put_bed(&mut out, Field::BED, &bed.to_bytes());
    out
}

fn read_beds(bytes: &[u8]) -> Result<Vec<Entry>, NotRead> {
    let (mut from, mut beds) = (Bytes(bytes), Vec::new());
    while !from.0.is_empty() {
        let [field] = from.array()?;
        let length = u32::from_le_bytes(from.array()?);
        let bytes = from.take(length.try_into().map_err(|_| NotRead)?)?;
        let field = Field(field);
        if ![Field::BED, Field::KEPT_BED].contains(&field) {
            return Err(NotRead);
        }
        Bed::read(&mut Bytes(bytes))?;
        beds.push((field, bytes.into()));
    }
    Ok(beds)
}

#[cfg(test)]
#[path = "dress_tests.rs"]
pub(super) mod tests;
