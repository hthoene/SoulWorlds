//! What can be done with the sets of a player from outside: look at one, take an item out, put one in.
//!
//! An item that goes from one player to another is in the record of one of them at any moment, and each
//! record is saved with its player in one go:
//!
//! ```mermaid
//! flowchart LR
//!     out["giver: item out, owed"] --> in["taker: item in, number noted"] --> over["giver: not owed any more"]
//! ```
//!
//! Whatever is cut off there is done again, and the number says whether it was done already.

use super::changes::Reading;
use super::dress::{Body, Drawers, Outfit, Seat, mend};
use super::set::candidates;
use super::value::{self, Item, Value, fit, pack, unpack, unpack_items};
use super::{Bytes, Field, NotRead, Record};
use crate::group::{Mode, Owner, Share, Shares, Whose};

/// So many numbers of items that have come are kept.
const MOST_GOT: usize = 1024;

/// A slot in a set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// Whose set.
    pub whose: Whose,
    /// The share.
    pub share: Share,
    /// The slot in it, counted from 0.
    pub slot: u8,
}

/// Items on their way to somebody.
#[derive(Clone, Debug, PartialEq)]
pub struct Owed {
    /// Their number. No two are the same.
    pub number: u64,
    /// The player who gets them.
    pub to: u128,
    /// Where they go; `None`: to what the player carries.
    pub spot: Option<Spot>,
    /// The items, as they are stored.
    pub goods: Vec<u8>,
}

impl Owed {
    /// The items.
    pub fn items(&self) -> Vec<value::Stored> {
        value::stored(&self.goods)
    }
}

/// What is to be done.
#[derive(Clone, Debug)]
pub enum Order {
    /// Look at the items in these sets.
    Look {
        /// Whose they are, and which shares.
        of: Vec<(Owner, Shares)>,
        /// For which game mode; that of the player if there is none.
        mode: Option<Mode>,
    },
    /// Take items out of a slot, for somebody.
    Take {
        /// The slot.
        from: Spot,
        /// What was seen there. If it is not there any more, nothing happens.
        seen: Vec<u8>,
        /// How many.
        count: u32,
        /// Their number from now on.
        number: u64,
        /// Who gets them.
        to: u128,
    },
    /// Put items in that somebody owes.
    Receive(Owed),
    /// They have come.
    Settle(u64),
    /// Put new items in, as far as there is room.
    Give {
        /// Whose set.
        owner: Owner,
        /// The game mode; as for looking.
        mode: Option<Mode>,
        /// The items, as they are stored.
        goods: Vec<u8>,
    },
}

/// Slots, each with its item as it is stored.
pub type Seen = Vec<(Spot, Option<Vec<u8>>)>;

/// How it went.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The slots that were asked for, each with its item as it is stored.
    Seen(Seen),
    /// It is done.
    Done,
    /// Something else is there by now.
    Changed,
    /// So many have found no room.
    Left(u32),
}

/// Does it, as one step.
pub fn run<B: Body>(
    order: &Order,
    record: &mut Record,
    seat: &Seat<'_>,
    body: &mut B,
) -> Result<Told, B::Error> {
    match order {
        Order::Look { of, mode } => look(record, (of, *mode), seat, body).map(Told::Seen),
        Order::Take {
            from,
            seen,
            count,
            number,
            to,
        } => {
            let owed = (*number, *to);
            take(record, *from, (seen, *count), owed, seat, body)
        }
        Order::Receive(owed) => receive(record, owed, seat, body),
        Order::Settle(number) => {
            let mut next = record.clone();
            next.settle_owed(*number);
            if next != *record {
                body.note(&next)?;
                *record = next;
            }
            Ok(Told::Done)
        }
        Order::Give { owner, mode, goods } => give(record, (*owner, *mode), goods, seat, body),
    }
}

/// Which set of a world or group is meant: the one the player carries if they carry one.
fn chosen(
    worn: &[(Whose, Shares)],
    owner: Owner,
    share: Share,
    mode: Option<Mode>,
    seat: &Seat<'_>,
) -> Whose {
    let is_it = |(whose, shares): &&(Whose, Shares)| {
        let is_mode = mode.is_none() || whose.mode.is_none() || whose.mode == mode;
        whose.owner == owner && shares.has(share) && is_mode
    };
    let mode = mode.or(seat.mode);
    let own = worn.iter().find(is_it);
    own.map_or(Whose { owner, mode }, |(whose, _)| *whose)
}

fn look<B: Body>(
    record: &Record,
    (of, mode): (&[(Owner, Shares)], Option<Mode>),
    seat: &Seat<'_>,
    body: &mut B,
) -> Result<Seen, B::Error> {
    let worn = seat.worn(record);
    let mut spots = Vec::new();
    for (owner, shares) in of {
        let own = shares.iter().filter(|share| value::slots(*share).is_some());
        spots.extend(own.map(|share| (chosen(&worn, *owner, share, mode, seat), share)));
    }
    let is_meant = |whose, share| spots.contains(&(whose, share));
    let mut copy = record.clone();
    let mut reading = Reading(body);
    let (_, seen) = mend(&mut copy, seat, is_meant, &mut reading, |drawers, body| {
        let mut seen = Vec::new();
        for (whose, share) in &spots {
            let items = drawers.open(*whose, *share, body).1;
            for slot in 0..value::slots(*share).unwrap_or(0) {
                let spot = Spot {
                    whose: *whose,
                    share: *share,
                    slot,
                };
                let item = items.iter().find(|item| item.slot == slot);
                let item = item.map(|item| single(item, body)).transpose()?;
                seen.push((spot, item));
            }
        }
        Ok(seen)
    })?;
    Ok(seen)
}

/// An item as it is stored alone, without its slot.
fn single<B: value::Stacks>(item: &Item<B::Stack>, body: &mut B) -> Result<Vec<u8>, B::Error> {
    let alone = Item {
        slot: 0,
        ..item.clone()
    };
    pack(&Value::Items(vec![alone]), body)
}

impl Drawers<'_> {
    /// Takes out the items of a share: from which set they are, and those the server knows. The others
    /// are left over there.
    fn open<B: value::Stacks>(
        &mut self,
        whose: Whose,
        share: Share,
        body: &mut B,
    ) -> (Whose, Vec<Item<B::Stack>>) {
        let code = share as u8;
        let has = |whose: &Whose| !self.sets.parts(*whose, |own| own == code).is_empty();
        let from = candidates(whose).find(has).unwrap_or(whose);
        let Some(bytes) = self.sets.take_share(from, share) else {
            return (from, Vec::new());
        };
        let Ok((Value::Items(items), rest)) = unpack(share, &bytes, body) else {
            self.sets.put_damaged(from, code, bytes);
            return (from, Vec::new());
        };
        if let Some(rest) = rest {
            self.sets.put_left(from, rest);
        }
        (from, items)
    }

    /// Puts them back.
    fn shut<B: value::Stacks>(
        &mut self,
        whose: Whose,
        share: Share,
        items: Vec<Item<B::Stack>>,
        body: &mut B,
    ) -> Result<(), B::Error> {
        if !items.is_empty() || self.sets.has_other(whose.owner, share) {
            let bytes = pack(&Value::Items(items), body)?;
            self.sets.put_share(whose, share, bytes);
        }
        Ok(())
    }
}

fn take<B: Body>(
    record: &mut Record,
    from: Spot,
    (seen, count): (&[u8], u32),
    (number, to): (u64, u128),
    seat: &Seat<'_>,
    body: &mut B,
) -> Result<Told, B::Error> {
    let is_meant = |whose, share| (whose, share) == (from.whose, from.share);
    let (_, told) = mend(record, seat, is_meant, body, |drawers, body| {
        let (whose, mut items) = drawers.open(from.whose, from.share, body);
        let at = items.iter().position(|item| item.slot == from.slot);
        let there = at.map(|at| single(&items[at], body)).transpose()?;
        let told = if let Some(at) = at.filter(|_| there.as_deref() == Some(seen)) {
            let count = count.clamp(1, items[at].count.max(1));
            let gone = Item {
                count,
                ..items[at].clone()
            };
            items[at].count -= count;
            if items[at].count == 0 {
                items.remove(at);
            }
            let goods = single(&gone, body)?;
            drawers.record.owe(&Owed {
                number,
                to,
                spot: None,
                goods,
            });
            Told::Done
        } else {
            Told::Changed
        };
        drawers.shut(whose, from.share, items, body)?;
        Ok(told)
    })?;
    Ok(told)
}

fn receive<B: Body>(
    record: &mut Record,
    owed: &Owed,
    seat: &Seat<'_>,
    body: &mut B,
) -> Result<Told, B::Error> {
    if record.has_got(owed.number) {
        return Ok(Told::Done);
    }
    // Without closing a menu, if there is room.
    if owed.spot.is_none() && pocket(record, owed, body)? == Told::Done {
        return Ok(Told::Done);
    }
    let worn = seat.worn(record);
    let carried = worn
        .iter()
        .find(|(_, own)| own.has(Share::InventoryContents));
    let spot = owed.spot.or(carried.map(|(whose, _)| Spot {
        whose: *whose,
        share: Share::InventoryContents,
        slot: u8::MAX,
    }));
    let Some(spot) = spot else {
        return Ok(Told::Left(1));
    };
    let is_meant = |whose, share| (whose, share) == (spot.whose, spot.share);
    mend(record, seat, is_meant, body, |drawers, body| {
        drawers.record.note_got(owed.number);
        let Ok((mut more, rest)) = unpack_items(&owed.goods, u8::MAX, body) else {
            // Whoever can read it finds it there.
            drawers
                .sets
                .put_damaged(spot.whose, 0x7f, owed.goods.clone());
            return Ok(());
        };
        if let Some(rest) = rest {
            drawers.sets.put_left(spot.whose, rest);
        }
        let (whose, mut items) = drawers.open(spot.whose, spot.share, body);
        let slots = value::slots(spot.share).unwrap_or(0);
        // First where it was meant to be.
        for item in &mut more {
            let most = body.most(&item.stack).max(1);
            match items.iter_mut().find(|own| own.slot == spot.slot) {
                Some(own) if body.is_same(&own.stack, &item.stack) && own.count < most => {
                    let moved = item.count.min(most - own.count);
                    own.count += moved;
                    item.count -= moved;
                }
                None if spot.slot < slots => {
                    let own = Item {
                        slot: spot.slot,
                        ..item.clone()
                    };
                    items.push(own);
                    item.count = 0;
                }
                _ => {}
            }
        }
        more.retain(|item| item.count > 0);
        let left = fit(&mut items, slots, more, body);
        drawers.shut(whose, spot.share, items, body)?;
        if !left.is_empty() {
            let bytes = pack(&Value::Items(left), body)?;
            drawers.sets.put_left(whose, bytes);
        }
        Ok(())
    })?;
    Ok(Told::Done)
}

/// Puts items into the inventory as it is, whosever it is.
fn pocket<B: Body>(record: &mut Record, owed: &Owed, body: &mut B) -> Result<Told, B::Error> {
    let own = Shares::of(&[Share::InventoryContents]);
    let old = body.read(own)?;
    let Some((_, Value::Items(items))) = old.first() else {
        return Ok(Told::Left(1));
    };
    let Ok((more, None)) = unpack_items(&owed.goods, u8::MAX, body) else {
        return Ok(Told::Left(1));
    };
    let mut items = items.clone();
    let left = fit(&mut items, 36, more, body);
    if !left.is_empty() {
        return Ok(Told::Left(1));
    }
    let mut next = record.clone();
    next.note_got(owed.number);
    body.note(&next)?;
    let as_outfit = |worn| Outfit {
        worn,
        hands: None,
        point: None,
    };
    let new = vec![(Share::InventoryContents, Value::Items(items))];
    if let Err(why) = body.write(&as_outfit(new)) {
        // If that is refused as well, nobody can do more.
        let _ = body.write(&as_outfit(old));
        let _ = body.note(record);
        return Err(why);
    }
    *record = next;
    Ok(Told::Done)
}

fn give<B: Body>(
    record: &mut Record,
    (owner, mode): (Owner, Option<Mode>),
    goods: &[u8],
    seat: &Seat<'_>,
    body: &mut B,
) -> Result<Told, B::Error> {
    let share = Share::InventoryContents;
    let whose = chosen(&seat.worn(record), owner, share, mode, seat);
    let is_meant = |own, other| (own, other) == (whose, share);
    let (_, left) = mend(record, seat, is_meant, body, |drawers, body| {
        let (from, mut items) = drawers.open(whose, share, body);
        let more =
            unpack_items(goods, u8::MAX, body).map_or_else(|NotRead| Vec::new(), |read| read.0);
        // No slot gets more than fits.
        let mut parts = Vec::new();
        for item in more {
            let most = body.most(&item.stack).max(1);
            let mut count = item.count;
            while count > 0 {
                let part = count.min(most);
                count -= part;
                parts.push(Item {
                    count: part,
                    ..item.clone()
                });
            }
        }
        let left = fit(&mut items, 36, parts, body);
        drawers.shut(from, share, items, body)?;
        Ok(left.iter().map(|item| item.count).sum())
    })?;
    Ok(if left == 0 {
        Told::Done
    } else {
        Told::Left(left)
    })
}

impl Record {
    /// Items on their way to others.
    pub fn owed(&self) -> Vec<Owed> {
        self.all(Field::OWED, read_owed).collect()
    }

    /// Notes some.
    pub fn owe(&mut self, owed: &Owed) {
        let mut out = owed.number.to_le_bytes().to_vec();
        out.extend(owed.to.to_le_bytes());
        out.push(owed.spot.is_some().into());
        if let Some(spot) = owed.spot {
            super::set::put_whose(&mut out, spot.whose);
            out.extend([spot.share as u8, spot.slot]);
        }
        out.extend(&owed.goods);
        self.add(Field::OWED, usize::MAX, out);
    }

    /// They have come.
    pub fn settle_owed(&mut self, number: u64) {
        self.retain(Field::OWED, read_owed, |owed| owed.number != number);
    }

    /// The numbers of the items that have come, as far as they are kept.
    pub fn got(&self) -> Vec<u64> {
        self.first(Field::GOT, read_got).unwrap_or_default()
    }

    /// Whether items with this number have come.
    pub fn has_got(&self, number: u64) -> bool {
        self.got().contains(&number)
    }

    fn note_got(&mut self, number: u64) {
        let mut all = self.got();
        all.push(number);
        let first = all.len().saturating_sub(MOST_GOT);
        let bytes = all[first..].iter().flat_map(|number| number.to_le_bytes());
        self.set(Field::GOT, Some(bytes.collect()));
    }
}

fn read_got(from: &mut Bytes<'_>) -> Result<Vec<u64>, NotRead> {
    let mut all = Vec::new();
    while !from.0.is_empty() {
        all.push(u64::from_le_bytes(from.array()?));
    }
    Ok(all)
}

fn read_owed(from: &mut Bytes<'_>) -> Result<Owed, NotRead> {
    let number = u64::from_le_bytes(from.array()?);
    let to = u128::from_le_bytes(from.array()?);
    let spot = if from.array()? == [0] {
        None
    } else {
        let whose = super::set::read_whose(from)?;
        let [share, slot] = from.array()?;
        let share = Share::numbered(share).ok_or(NotRead)?;
        Some(Spot { whose, share, slot })
    };
    let goods = std::mem::take(&mut from.0).to_vec();
    Ok(Owed {
        number,
        to,
        spot,
        goods,
    })
}

/// One item as it is stored, for a menu or an order.
pub fn wrap<B: value::Stacks>(
    count: u32,
    stack: B::Stack,
    stacks: &mut B,
) -> Result<Vec<u8>, B::Error> {
    let item = Item {
        slot: 0,
        count,
        stack,
    };
    pack(&Value::Items(vec![item]), stacks)
}

/// The way back; `None` if the server does not know it.
pub fn unwrap<B: value::Stacks>(bytes: &[u8], stacks: &mut B) -> Option<(u32, B::Stack)> {
    let (items, _) = unpack_items(bytes, u8::MAX, stacks).ok()?;
    items
        .into_iter()
        .next()
        .map(|item| (item.count, item.stack))
}
