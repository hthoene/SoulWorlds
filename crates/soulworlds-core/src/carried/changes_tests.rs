//! Counts every item while many players are changed, items go from one to another, and everything stops at
//! any point.

use soulkit::testing::Rng;

use super::super::dress::tests::{Doll, Stack, count, go, item, view, wants};
use super::super::{Now, Order, Owed, Record, Spot, Told, run, wrap};
use super::*;
use crate::group::Group;
use crate::view::View;
use crate::world::Identity;

const HERE: Share = Share::InventoryContents;

fn group() -> Owner {
    Owner::Group(Group::first().number)
}

fn world(number: u128) -> Owner {
    Owner::World(Identity(number))
}

fn on<R>(
    doll: &mut Doll,
    view: &View,
    at: &str,
    what: impl FnOnce(&mut Record, &Seat<'_>, &mut Doll) -> Result<R, ()>,
) -> Result<R, ()> {
    let now = Now {
        view,
        others: &|_| None,
    };
    let seat = Seat {
        home: &wants(view, at),
        mode: None,
        now: &now,
    };
    let mut record = doll.record();
    let before = record.clone();
    let result = what(&mut record, &seat, doll);
    if result.is_err() {
        assert_eq!(record, before);
    }
    result
}

fn change(number: u64, what: What) -> Arc<Change> {
    Arc::new(Change {
        number,
        made: number,
        who: Who::All,
        what,
        is_done: false,
        is_fixed: false,
    })
}

fn clear(of: Owner) -> What {
    What::Clear {
        of: Some(vec![of]),
        shares: Shares::ALL,
        modes: Vec::new(),
    }
}

fn get(doll: &mut Doll, view: &View, at: &str, changes: &[Arc<Change>]) -> Result<(), ()> {
    on(doll, view, at, |record, seat, doll| {
        catch_up(record, (1, 50), changes, seat, doll).map(drop)
    })
}

#[test]
fn a_cleared_set_comes_back_beside_what_was_found_since() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    doll.items(HERE).push(item(3, 1, 20));
    let start = count(&doll);
    let mut all = vec![change(1, clear(group()))];
    get(&mut doll, &view, "overworld", &all).unwrap();
    assert_eq!(*doll.items(HERE), []);
    doll.items(HERE).push(item(3, 2, 5));
    // Once is enough.
    get(&mut doll, &view, "overworld", &all).unwrap();
    assert_eq!(doll.items(HERE), &[item(3, 2, 5)]);

    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    all.push(change(2, What::Undo(1)));
    get(&mut doll, &view, "a", &all).unwrap();
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    let mut both = start;
    both.insert(2, 5);
    assert_eq!(count(&doll), both);
    assert_eq!(doll.record().undoable(), Vec::<u64>::new());

    // Whoever comes later gets neither of them.
    let mut late = Doll::default();
    late.items(HERE).push(item(0, 1, 1));
    get(&mut late, &view, "overworld", &all).unwrap();
    assert_eq!(late.items(HERE), &[item(0, 1, 1)]);
}

#[test]
fn a_copy_goes_to_worlds_whether_it_is_carried_or_not() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    doll.items(HERE).push(item(3, 1, 20));
    let copy = |number, from, to| {
        let to = vec![(to, Shares::ALL)];
        let modes = Vec::new();
        change(number, What::Copy { from, to, modes })
    };
    let all = [copy(1, group(), world(2)), copy(2, world(4), world(3))];
    get(&mut doll, &view, "overworld", &all).unwrap();
    assert_eq!(doll.items(HERE), &[item(3, 1, 20)]);
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    assert_eq!(doll.items(HERE), &[item(3, 1, 20)]);
    // The copy is gone again, and the original stays.
    doll.items(HERE).push(item(5, 7, 1));
    get(&mut doll, &view, "a", &[change(3, What::Undo(1))]).unwrap();
    assert_eq!(
        doll.items(HERE),
        &[Item {
            slot: 0,
            ..item(0, 7, 1)
        }]
    );
    go(&mut doll, &view, ("a", "overworld"), None).unwrap();
    assert_eq!(doll.items(HERE), &[item(3, 1, 20)]);
}

#[test]
fn somebody_gets_the_sets_of_another_one() {
    let view = view(|_| {});
    let (mut anna, mut ben) = (Doll::default(), Doll::default());
    anna.items(HERE).push(item(3, 1, 20));
    go(&mut anna, &view, ("overworld", "a"), None).unwrap();
    anna.items(HERE).push(item(1, 2, 2));
    let before = anna.clone();
    let sets = on(&mut anna, &view, "a", |record, seat, doll| {
        gather(record, None, &[], seat, doll)
    });
    let sets = sets.unwrap();
    assert_eq!(count(&anna), count(&before));
    assert_eq!(Sets::read(&sets.to_bytes()), Ok(sets.clone()));
    ben.items(HERE).push(item(8, 9, 9));
    get(
        &mut ben,
        &view,
        "overworld",
        &[change(1, What::Put(Arc::new(sets)))],
    )
    .unwrap();
    assert_eq!(ben.items(HERE), &[item(3, 1, 20)]);
    go(&mut ben, &view, ("overworld", "a"), None).unwrap();
    assert_eq!(ben.items(HERE), &[item(1, 2, 2)]);
}

/// All slots of a set.
fn look(doll: &mut Doll, view: &View, at: &str, of: Owner) -> Vec<(Spot, Vec<u8>)> {
    let of = vec![(of, Shares::ALL)];
    let order = Order::Look { of, mode: None };
    let seen = on(doll, view, at, |record, seat, doll| {
        run(&order, record, seat, doll)
    });
    let Told::Seen(seen) = seen.unwrap() else {
        panic!("nothing seen");
    };
    seen.into_iter()
        .filter_map(|(spot, item)| Some((spot, item?)))
        .collect()
}

#[test]
fn two_who_take_the_same_get_it_once() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    doll.items(HERE).extend([item(3, 1, 20), item(4, 2, 1)]);
    let seen = look(&mut doll, &view, "overworld", group());
    assert_eq!(seen.len(), 2);
    let take = |number| Order::Take {
        from: seen[0].0,
        seen: seen[0].1.clone(),
        count: 20,
        number,
        to: 5,
    };
    let mut told = Vec::new();
    for number in [1, 2] {
        told.push(on(&mut doll, &view, "overworld", |record, seat, doll| {
            run(&take(number), record, seat, doll)
        }));
    }
    assert_eq!(told, [Ok(Told::Done), Ok(Told::Changed)]);
    assert_eq!(doll.items(HERE), &[item(4, 2, 1)]);
    assert_eq!(doll.record().owed().len(), 1);
}

#[test]
fn every_item_is_there_once_wherever_it_stops() {
    let view = view(|_| {});
    let names = ["overworld", "a", "b", "c"];
    let owners = [group(), world(2), world(3), world(4)];
    for seed in 0..300 {
        let mut random = Rng::new(seed);
        let mut pick = |most: u32| random.below(most) as usize;
        let mut dolls = [Doll::default(), Doll::default()];
        let mut at = [0, 0];
        let mut number = 0;
        for doll in &mut dolls {
            for slot in 0..u8::try_from(pick(36)).unwrap() {
                let kind = u32::try_from(pick(5)).unwrap();
                let count = u32::try_from(pick(64)).unwrap() + 1;
                doll.items(HERE).push(item(slot, kind, count));
            }
        }
        let sum = |dolls: &[Doll; 2]| {
            let mut all = count(&dolls[0]);
            for (kind, more) in count(&dolls[1]) {
                *all.entry(kind).or_insert(0) += more;
            }
            // What was given and has come is not on its way any more.
            for (giver, taker) in [(0, 1), (1, 0)] {
                let taken = dolls[taker].record();
                for owed in dolls[giver].record().owed() {
                    if !taken.has_got(owed.number) {
                        for item in value::stored(&owed.goods) {
                            *all.entry(kind_of(&item)).or_insert(0) += u64::from(item.count);
                        }
                    }
                }
            }
            all
        };
        let start = sum(&dolls);
        for _ in 0..60 {
            let who = pick(2);
            dolls[who]
                .refuses
                .set((pick(3) == 0).then_some(u32::try_from(pick(12)).unwrap()));
            match pick(5) {
                0 => {
                    let to = pick(4);
                    if go(&mut dolls[who], &view, (names[at[who]], names[to]), None).is_ok() {
                        at[who] = to;
                    }
                }
                1 | 2 => {
                    // Out of a set of one, for the other.
                    dolls[who].refuses.set(None);
                    let seen = look(&mut dolls[who], &view, names[at[who]], owners[pick(4)]);
                    if !seen.is_empty() {
                        let (from, item) = &seen[pick(u32::try_from(seen.len()).unwrap())];
                        number += 1;
                        let order = Order::Take {
                            from: *from,
                            seen: item.clone(),
                            count: u32::try_from(pick(64)).unwrap(),
                            number,
                            to: 1 - who as u128,
                        };
                        dolls[who]
                            .refuses
                            .set((pick(3) == 0).then_some(u32::try_from(pick(9)).unwrap()));
                        let _ = on(
                            &mut dolls[who],
                            &view,
                            names[at[who]],
                            |record, seat, doll| run(&order, record, seat, doll),
                        );
                    }
                }
                _ => {
                    let other = 1 - who;
                    for mut owed in dolls[who].record().owed() {
                        if pick(2) == 0 {
                            let whose = Whose {
                                owner: owners[pick(4)],
                                mode: None,
                            };
                            let share = [HERE, Share::ArmorContents, Share::EnderChest][pick(3)];
                            let slot = u8::try_from(pick(4)).unwrap();
                            owed.spot = Some(Spot { whose, share, slot });
                        }
                        let come = on(
                            &mut dolls[other],
                            &view,
                            names[at[other]],
                            |record, seat, doll| {
                                run(&Order::Receive(owed.clone()), record, seat, doll)
                            },
                        );
                        // Cut off before it is settled: it comes once more.
                        if come.is_ok() && pick(3) > 0 {
                            let _ = on(
                                &mut dolls[who],
                                &view,
                                names[at[who]],
                                |record, seat, doll| {
                                    run(&Order::Settle(owed.number), record, seat, doll)
                                },
                            );
                        }
                    }
                }
            }
            for doll in &dolls {
                doll.refuses.set(None);
            }
            assert_eq!(sum(&dolls), start, "seed {seed}");
        }
    }
}

fn kind_of(item: &value::Stored) -> u32 {
    let doll = &mut Doll::default();
    let stack: Option<Stack> = super::super::Stacks::stack(doll, item.version, &item.form);
    stack.unwrap().0
}

#[test]
fn clearing_and_taking_back_loses_nothing_wherever_it_stops() {
    let view = view(|_| {});
    let names = ["overworld", "a", "b"];
    for seed in 0..300 {
        let mut random = Rng::new(seed);
        let mut doll = Doll::default();
        let mut at = 0;
        for slot in 0..36 {
            doll.items(HERE)
                .push(item(slot, random.below(5), 1 + random.below(64)));
        }
        go(&mut doll, &view, ("overworld", "a"), None).unwrap();
        for slot in 0..20 {
            doll.items(HERE)
                .push(item(slot, random.below(5), 1 + random.below(64)));
        }
        go(&mut doll, &view, ("a", "overworld"), None).unwrap();
        let start = count(&doll);
        let what = What::Clear {
            of: None,
            shares: Shares::ALL,
            modes: Vec::new(),
        };
        let mut all = vec![change(1, what)];
        let mut found = 0;
        for step in 0..14 {
            doll.refuses
                .set((random.below(2) == 0).then_some(random.below(20)));
            let _ = get(&mut doll, &view, names[at], &all);
            let to = random.below(3) as usize;
            if go(&mut doll, &view, (names[at], names[to]), None).is_ok() {
                at = to;
            }
            doll.refuses.set(None);
            if step == 6 {
                get(&mut doll, &view, names[at], &all).unwrap();
                assert!(count(&doll).is_empty(), "seed {seed}");
                all.push(change(2, What::Undo(1)));
                doll.items(HERE).push(item(8, 77, 3));
                found = 3;
            }
        }
        get(&mut doll, &view, names[at], &all).unwrap();
        let mut now = count(&doll);
        assert_eq!(now.remove(&77), Some(found), "seed {seed}");
        assert_eq!(now, start, "seed {seed}");
    }
}

#[test]
fn new_items_fill_a_set_as_far_as_there_is_room() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    doll.items(HERE)
        .extend((1..36).map(|slot| item(slot, 1, 64)));
    let goods = wrap(100, (2, 64), &mut doll).unwrap();
    let order = |owner| Order::Give {
        owner,
        mode: None,
        goods: goods.clone(),
    };
    let give = |doll: &mut Doll, owner| {
        on(doll, &view, "overworld", |record, seat, doll| {
            run(&order(owner), record, seat, doll)
        })
    };
    assert_eq!(give(&mut doll, group()), Ok(Told::Left(36)));
    assert_eq!(give(&mut doll, world(3)), Ok(Told::Done));
    assert_eq!(count(&doll)[&2], 164);
    // The same items again are not the same once more.
    let owed = Owed {
        number: 3,
        to: 1,
        spot: None,
        goods,
    };
    for _ in 0..2 {
        let told = on(&mut doll, &view, "overworld", |record, seat, doll| {
            run(&Order::Receive(owed.clone()), record, seat, doll)
        });
        assert_eq!(told, Ok(Told::Done));
    }
    assert_eq!(count(&doll)[&2], 264);
}

#[test]
fn a_game_mode_that_is_cleared_does_not_get_what_all_had_before() {
    let view = view(|_| {});
    let mut doll = Doll::default();
    doll.items(HERE).push(item(3, 1, 20));
    // Put away while game modes had none of their own.
    go(&mut doll, &view, ("overworld", "a"), None).unwrap();
    let all = [change(
        1,
        What::Clear {
            of: Some(vec![group()]),
            shares: Shares::ALL,
            modes: vec![Mode(1)],
        },
    )];
    get(&mut doll, &view, "a", &all).unwrap();
    let modes = Some((1, 1));
    go(&mut doll, &view, ("a", "overworld"), modes).unwrap();
    assert_eq!(*doll.items(HERE), []);
    go(&mut doll, &view, ("overworld", "a"), modes).unwrap();
    let modes = Some((0, 0));
    go(&mut doll, &view, ("a", "overworld"), modes).unwrap();
    assert_eq!(doll.items(HERE).len(), 1);
}
