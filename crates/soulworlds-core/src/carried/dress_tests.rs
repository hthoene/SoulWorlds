//! Counts every item through thousands of changes that may stop at any point.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;

use soulkit::testing::Rng;

use super::super::tests::then;
use super::super::{Effect, Form, LastPlace, default, slots};
use super::*;
use crate::group::{Group, Owner, Worlds};
use crate::name::Key;
use crate::settings::Settings;
use crate::view::View;
use crate::world::{Entry, Environment, Identity};

/// Which item, and how many fit into a slot.
pub(crate) type Stack = (u32, u32);

/// A player without a server.
#[derive(Clone, Default)]
pub(crate) struct Doll {
    worn: BTreeMap<u8, Value<Stack>>,
    hands: Vec<Item<Stack>>,
    point: Option<Point>,
    noted: Vec<u8>,
    /// After so many calls the server refuses one.
    pub(crate) refuses: Cell<Option<u32>>,
    /// Items nobody knows for the time being.
    unknown: Option<u32>,
}

impl Doll {
    fn call(&self) -> Result<(), ()> {
        match self.refuses.get() {
            Some(0) => {
                self.refuses.set(None);
                Err(())
            }
            left => {
                self.refuses.set(left.map(|left| left - 1));
                Ok(())
            }
        }
    }

    pub(crate) fn items(&mut self, share: Share) -> &mut Vec<Item<Stack>> {
        let of = self
            .worn
            .entry(share as u8)
            .or_insert(Value::Items(Vec::new()));
        match of {
            Value::Items(items) => items,
            _ => panic!("no items"),
        }
    }

    /// What is noted with them.
    pub(crate) fn record(&self) -> Record {
        if self.noted.is_empty() {
            Record::default()
        } else {
            Record::read(&self.noted).unwrap()
        }
    }

    #[allow(clippy::cast_possible_truncation, reason = "all of them are whole")]
    fn number(&self, share: Share) -> i32 {
        match self
            .worn
            .get(&(share as u8))
            .cloned()
            .unwrap_or_else(|| default(share))
        {
            Value::Number(number) => number as i32,
            _ => panic!("no number"),
        }
    }
}

impl Stacks for Doll {
    type Stack = Stack;
    type Error = ();

    fn version(&self) -> i32 {
        7
    }

    fn form(&mut self, (item, most): &Stack) -> Result<Form, ()> {
        self.call()?;
        Ok(if *most == 64 {
            Form::Plain(format!("minecraft:i{item}").into())
        } else {
            Form::Whole([item.to_le_bytes(), most.to_le_bytes()].concat().into())
        })
    }

    fn stack(&mut self, version: i32, form: &Form) -> Option<Stack> {
        assert_eq!(version, 7);
        let (item, most) = match form {
            Form::Plain(id) => (id.strip_prefix("minecraft:i")?.parse().ok()?, 64),
            Form::Whole(bytes) => {
                let (item, most) = bytes.split_at(4);
                let number = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap());
                (number(item), number(most))
            }
        };
        (self.unknown != Some(item)).then_some((item, most))
    }

    fn most(&self, stack: &Stack) -> u32 {
        stack.1
    }

    fn is_same(&self, one: &Stack, other: &Stack) -> bool {
        one == other
    }
}

impl Body for Doll {
    fn close(&mut self) -> Result<Vec<Item<Stack>>, ()> {
        self.call()?;
        Ok(std::mem::take(&mut self.hands))
    }

    fn read(&mut self, shares: Shares) -> Result<Worn<Stack>, ()> {
        self.call()?;
        let of = |share: Share| {
            let own = self.worn.get(&(share as u8)).cloned();
            (share, own.unwrap_or_else(|| default(share)))
        };
        Ok(shares.iter().map(of).collect())
    }

    fn write(&mut self, new: &Outfit<Stack>) -> Result<(), ()> {
        // One after the other, so that it can stop in between.
        for (share, value) in &new.worn {
            self.call()?;
            if let (Value::Items(items), Some(slots)) = (value, slots(*share)) {
                let mut own: Vec<_> = items.iter().map(|item| item.slot).collect();
                own.sort_unstable();
                own.dedup();
                assert_eq!(own.len(), items.len(), "two in one slot");
                assert!(own.iter().all(|slot| *slot < slots));
            }
            self.worn.insert(*share as u8, value.clone());
        }
        if let Some(hands) = &new.hands {
            self.call()?;
            self.hands.clone_from(hands);
        }
        if let Some(point) = &new.point {
            self.call()?;
            self.point.clone_from(point);
        }
        Ok(())
    }

    fn note(&mut self, record: &Record) -> Result<(), ()> {
        self.call()?;
        self.noted = record.to_bytes();
        Ok(())
    }
}

/// How many there are of each item, on the player and in the record.
pub(crate) fn count(doll: &Doll) -> BTreeMap<u32, u64> {
    let mut all = BTreeMap::new();
    let mut add = |item: u32, count: u32| *all.entry(item).or_insert(0) += u64::from(count);
    let worn = doll.worn.values().filter_map(|value| match value {
        Value::Items(items) => Some(items),
        _ => None,
    });
    for item in worn.flatten().chain(&doll.hands) {
        add(item.stack.0, item.count);
    }
    let mut reader = Doll::default();
    for set in Record::read(&doll.noted).unwrap_or_default().sets() {
        for (code, bytes) in set.entries() {
            let is_items = code & 0x7f == 0x7f
                || Share::numbered(code & 0x7f).is_some_and(|share| slots(share).is_some());
            if is_items {
                let (items, rest) = unpack_items(bytes, u8::MAX, &mut reader).unwrap();
                assert!(rest.is_none());
                for item in items {
                    add(item.stack.0, item.count);
                }
            }
        }
    }
    all
}

pub(crate) fn view(edit: impl FnOnce(&mut Settings)) -> View {
    let mut settings = Settings::default();
    edit(&mut settings);
    let names = [("overworld", 1), ("a", 2), ("b", 3), ("c", 4)];
    let entries = names.map(|(name, identity)| {
        let mut entry = Entry::new(name, Key::parse(name).unwrap(), Environment::Normal);
        entry.identity = Some(Identity(identity));
        entry
    });
    let mut view = View::new(Arc::new(settings), entries.into());
    view.has_inventories = true;
    view.change_groups(|all| all.set(Group::first()));
    view
}

pub(crate) fn wants(view: &View, name: &str) -> Wants {
    let world = view.get(&Key::parse(name).unwrap()).unwrap();
    view.wants_of(name, &world.entry.key, world.entry.identity)
}

/// Goes from one world to another.
pub(crate) fn go(
    doll: &mut Doll,
    view: &View,
    ways: (&str, &str),
    modes: Option<(u8, u8)>,
) -> Result<Unread, ()> {
    let now = Now {
        view,
        others: &|_| None,
    };
    let going = Going {
        wants: &wants(view, ways.1),
        home: &wants(view, ways.0),
        modes: modes.map(|(was, will)| (Mode(was), Mode(will))),
        now: &now,
    };
    let mut record = if doll.noted.is_empty() {
        Record::default()
    } else {
        Record::read(&doll.noted).unwrap()
    };
    let before = record.clone();
    let result = dress(&mut record, &going, doll);
    if result.is_err() {
        assert_eq!(record, before);
    } else if !doll.noted.is_empty() {
        assert_eq!(record.to_bytes(), doll.noted);
    }
    result
}

pub(crate) fn item(slot: u8, item: u32, count: u32) -> Item<Stack> {
    let stack = (item, 64);
    Item { slot, count, stack }
}

#[test]
fn each_world_has_its_own_and_a_group_shares() {
    let mut view = view(|_| {});
    let mut pair = Group::new("pair");
    pair.worlds = vec![Worlds::read("a").unwrap(), Worlds::read("b").unwrap()];
    pair.shares = Shares::read(["inventory"]).unwrap();
    view.change_groups(|all| all.set(pair));
    let mut doll = Doll::default();
    doll.items(Share::InventoryContents).push(item(3, 1, 20));
    doll.items(Share::ArmorContents).push(item(2, 2, 1));
    doll.worn.insert(Share::Lvl as u8, Value::Number(30.0));
    let speed = Effect {
        id: "minecraft:speed".into(),
        amplifier: 1,
        duration: 600,
        flags: 3,
    };
    let effects = Value::Effects(vec![speed], 4.0);
    doll.worn
        .insert(Share::PotionEffects as u8, effects.clone());

    let start = doll.clone();
    assert_eq!(
        go(&mut doll, &view, ("overworld", "a"), None),
        Ok(Unread::default())
    );
    assert_eq!(doll.items(Share::InventoryContents), &[]);
    assert_eq!(
        (doll.number(Share::Lvl), doll.number(Share::HitPoints)),
        (0, 20)
    );
    doll.items(Share::InventoryContents).push(item(0, 5, 64));
    doll.worn.insert(Share::Lvl as u8, Value::Number(3.0));
    go(&mut doll, &view, ("a", "b"), None).unwrap();
    assert_eq!(doll.items(Share::InventoryContents), &[item(0, 5, 64)]);
    assert_eq!(doll.number(Share::Lvl), 0, "the group does not share it");
    go(&mut doll, &view, ("b", "a"), None).unwrap();
    assert_eq!(doll.number(Share::Lvl), 3);
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(doll.worn[&(Share::PotionEffects as u8)], effects);
    assert_eq!(
        doll.items(Share::InventoryContents),
        start.clone().items(Share::InventoryContents)
    );
    assert_eq!(doll.number(Share::Lvl), 30);
    // Nothing was in b, and an empty set takes nothing.
    let record = Record::read(&doll.noted).unwrap();
    assert_eq!(record.sets().count(), 2);
}

#[test]
fn what_is_in_the_hands_comes_along_and_what_finds_no_room_comes_back_later() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    let full = (0..36).map(|slot| item(slot, 1, if slot == 9 { 60 } else { 64 }));
    doll.items(Share::InventoryContents).extend(full);
    doll.hands = vec![item(0, 1, 10), item(2, 9, 5)];
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    assert!(doll.hands.is_empty() && doll.items(Share::InventoryContents).is_empty());
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(doll.items(Share::InventoryContents)[9].count, 64);
    assert_eq!(count(&doll), BTreeMap::from([(1, 36 * 64 + 6), (9, 5)]));
    doll.items(Share::InventoryContents).truncate(30);
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(doll.items(Share::InventoryContents).len(), 32);
    assert_eq!(Record::read(&doll.noted).unwrap().sets().count(), 0);
}

#[test]
fn what_cannot_be_read_stays() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    doll.items(Share::InventoryContents)
        .extend([item(0, 1, 5), item(1, 2, 5)]);
    doll.items(Share::EnderChest).push(item(0, 3, 5));
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    // One item is unknown for a while.
    doll.unknown = Some(2);
    let unread = go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!((unread.items, unread.shares), (1, Shares::NONE));
    assert_eq!(doll.items(Share::InventoryContents), &[item(0, 1, 5)]);
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    assert_eq!(
        go(&mut doll, &view, ("a", "overworld"), None),
        Ok(Unread::default()),
        "told once"
    );
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    doll.unknown = None;
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(count(&doll), BTreeMap::from([(1, 5), (2, 5), (3, 5)]));
    assert_eq!(doll.items(Share::InventoryContents).len(), 2);

    // A whole share is damaged.
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    let at = doll.noted.windows(4).position(|own| own == [36, 0, 0, 0]);
    assert_eq!(at, None);
    let mut record = Record::read(&doll.noted).unwrap();
    let whose = record.sets().next().unwrap().whose;
    let mut sets = record.open_sets();
    sets.take_share(whose, Share::InventoryContents).unwrap();
    sets.put_share(whose, Share::InventoryContents, vec![1, 2, 3]);
    record.close_sets(sets);
    doll.noted = record.to_bytes();
    let unread = go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(unread.shares, Shares::of(&[Share::InventoryContents]));
    assert_eq!(doll.items(Share::InventoryContents), &[]);
    assert_eq!(doll.items(Share::EnderChest).len(), 1);
    doll.items(Share::InventoryContents).push(item(4, 4, 4));
    for _ in 0..3 {
        go(&mut doll, &view, ("overworld", "a"), None).unwrap();
        assert_eq!(
            go(&mut doll, &view, ("a", "overworld"), None),
            Ok(Unread::default())
        );
    }
    assert_eq!(doll.items(Share::InventoryContents), &[item(4, 4, 4)]);
    assert!(doll.noted.windows(3).any(|own| own == [1, 2, 3]));
}

#[test]
fn game_modes_have_their_own_and_nothing_is_forgotten_when_that_changes() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    let held = |doll: &mut Doll| {
        doll.items(Share::InventoryContents)
            .iter()
            .map(|one| one.stack.0)
            .collect::<Vec<_>>()
    };
    doll.items(Share::InventoryContents).push(item(0, 1, 1));
    // Without sets of their own nothing happens.
    go(&mut doll, &view, ("a", "a"), None).unwrap();
    assert_eq!(held(&mut doll), [1]);
    // Now they have some: survival keeps what is there.
    go(&mut doll, &view, ("a", "a"), Some((0, 1))).unwrap();
    assert_eq!(held(&mut doll), [0; 0]);
    doll.items(Share::InventoryContents).push(item(0, 2, 1));
    go(&mut doll, &view, ("a", "a"), Some((1, 0))).unwrap();
    assert_eq!(held(&mut doll), [1]);
    go(&mut doll, &view, ("a", "b"), Some((0, 0))).unwrap();
    // And none again: the one of survival is taken, that of creative stays.
    go(&mut doll, &view, ("b", "a"), None).unwrap();
    assert_eq!(held(&mut doll), [1]);
    doll.items(Share::InventoryContents).clear();
    go(&mut doll, &view, ("a", "b"), None).unwrap();
    go(&mut doll, &view, ("b", "a"), None).unwrap();
    assert_eq!(
        held(&mut doll),
        [0; 0],
        "nobody gets that of another game mode for an empty one"
    );
    go(&mut doll, &view, ("a", "a"), Some((0, 1))).unwrap();
    assert_eq!(held(&mut doll), [2]);
}

#[test]
fn respawn_points_go_with_the_set() {
    let mut view = view(|_| {});
    let mut doll = Doll::default();
    let bed = |world: &str, identity, x| Bed {
        world: then(world, identity),
        at: [x, 64, 0],
        yaw: 0.0,
        pitch: 0.0,
        is_forced: false,
    };
    let mut record = Record::default();
    record.set_bed(Some(&bed("overworld", 1, 5)));
    record.keep_bed(&bed("old", 77, 6));
    doll.point = record.bed().map(|bed| bed.point(bed.world.key.clone()));
    doll.noted = record.to_bytes();
    let own = doll.point.clone();
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    assert_eq!(doll.point, None);
    let record = Record::read(&doll.noted).unwrap();
    assert_eq!((record.bed(), record.kept_beds().count()), (None, 0));
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(doll.point, own);
    assert_eq!(Record::read(&doll.noted).unwrap().kept_beds().count(), 1);
    // Meanwhile another world has the name.
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    view.edit(&Key::parse("overworld").unwrap(), |world| {
        world.identity = Some(Identity(9));
    });
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(doll.point, None);
    assert_eq!(Record::read(&doll.noted).unwrap().kept_beds().count(), 2);
}

#[test]
fn nothing_is_lost_or_doubled_wherever_it_stops() {
    let mut random = Rng::new(17);
    let names = ["overworld", "a", "b", "c"];
    let words = [
        "all",
        "inventory",
        "stats,ender_chest",
        "armor,off_hand,xp",
        "-inventory_contents",
    ];
    for _ in 0..60 {
        let mut view = view(|_| {});
        let mut doll = Doll {
            noted: Record::default().to_bytes(),
            ..Doll::default()
        };
        for share in Share::all() {
            doll.worn.insert(share as u8, default(share));
        }
        let mut chest: BTreeMap<u32, u64> = BTreeMap::new();
        // Player and chest are saved in one go.
        let mut saved = (doll.clone(), chest.clone(), 0);
        let (mut here, mut mode, mut next) = (0, 0, 1);
        let mut has_modes = false;
        for _ in 0..200 {
            let total = |doll: &Doll, chest: &BTreeMap<u32, u64>| {
                let mut all = count(doll);
                for (item, more) in chest {
                    *all.entry(*item).or_insert(0) += more;
                }
                all
            };
            let before = total(&doll, &chest);
            let mut expected = before.clone();
            match random.below(12) {
                0..=4 => {
                    let to = random.below(4) as usize;
                    let to_mode = if random.below(4) == 0 {
                        [0, 1, 2, 3][random.below(4) as usize]
                    } else {
                        mode
                    };
                    if random.below(3) == 0 {
                        doll.refuses.set(Some(random.below(40)));
                    }
                    let modes = has_modes.then_some((mode, to_mode));
                    // Refused or not, they are there. The next change makes up for it.
                    let was = doll.clone();
                    if go(&mut doll, &view, (names[here], names[to]), modes).is_err() {
                        assert_eq!((&doll.worn, &doll.hands), (&was.worn, &was.hands));
                        assert_eq!(doll.noted, was.noted);
                    }
                    doll.refuses.set(None);
                    (here, mode) = (to, to_mode);
                }
                5 | 6 => {
                    let share = [
                        Share::InventoryContents,
                        Share::ArmorContents,
                        Share::EnderChest,
                        Share::OffHand,
                    ][random.below(4) as usize];
                    let items = doll.items(share);
                    if let Some(slot) = (0..slots(share).unwrap())
                        .find(|slot| items.iter().all(|one| one.slot != *slot))
                    {
                        let most = if random.below(2) == 0 { 64 } else { 1 };
                        items.push(Item {
                            slot,
                            count: random.below(most) + 1,
                            stack: (next, most),
                        });
                        *expected.entry(next).or_insert(0) +=
                            u64::from(items.last().unwrap().count);
                        next += random.below(2);
                    }
                }
                7 => {
                    // As if picked up from a slot.
                    let lying = u8::try_from(doll.hands.len()).unwrap();
                    if lying < 5
                        && let Some(mut item) = doll.items(Share::InventoryContents).pop()
                    {
                        item.slot = lying;
                        doll.hands.push(item);
                    }
                }
                8 => {
                    if let Some(item) = doll.items(Share::InventoryContents).pop() {
                        *chest.entry(item.stack.0).or_insert(0) += u64::from(item.count);
                    }
                }
                9 => {
                    if random.below(2) == 0 {
                        saved = (doll.clone(), chest.clone(), here);
                    } else {
                        (doll, chest, here) = saved.clone();
                        expected = total(&doll, &chest);
                    }
                }
                10 => {
                    let mut group = Group::new(["g", "default"][random.below(2) as usize]);
                    group.shares =
                        Shares::read(words[random.below(5) as usize].split(',')).unwrap();
                    let own = names.iter().filter(|_| random.below(2) == 0);
                    group.worlds = own.map(|name| Worlds::read(name).unwrap()).collect();
                    view.change_groups(|all| all.set(group));
                }
                _ => has_modes = random.below(2) == 0,
            }
            assert_eq!(total(&doll, &chest), expected);
        }
    }
}

#[test]
fn last_locations_belong_to_worlds_and_groups() {
    let mut record = Record::default();
    let place = |x| LastPlace {
        world: then("a", 2),
        at: [x, 64.0, 0.0],
        yaw: 0.0,
        pitch: 0.0,
    };
    record.set_last_location(Owner::Group(2), Some(&place(1.0)));
    record.set_last_location(Owner::World(Identity(2)), Some(&place(2.0)));
    record.set_last_location(Owner::Group(2), Some(&place(3.0)));
    let record = Record::read(&record.to_bytes()).unwrap();
    assert_eq!(record.last_location(Owner::Group(2)), Some(place(3.0)));
    assert_eq!(
        record.last_location(Owner::World(Identity(2))),
        Some(place(2.0))
    );
    let mut without = record.clone();
    without.set_last_location(Owner::Group(2), None);
    assert_eq!(without.last_location(Owner::Group(2)), None);
}
