//! Speed of what handlers ask and of changes, with 1,000 worlds.

#[path = "../tests/worlds/mod.rs"]
mod worlds;

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::state::State;
use soulworlds_core::portal::{Portal, Portals};
use soulworlds_core::view::{Rule, View};
use worlds::{COUNT, key, number, view};

const PLAYERS: i32 = 500;

#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn asking(c: &mut Criterion) {
    let state = State::new(view());
    c.bench_function("does_a_rule_count", |b| {
        b.iter(|| {
            state
                .read()
                .rules(black_box(number(500)))
                .has(Rule::NoFighting)
        });
    });
    c.bench_function("a_property", |b| {
        b.iter(|| {
            let view = state.read();
            let world = view.at(black_box(number(500)));
            world.expect("the world").entry.properties.play.pvp
        });
    });
    for (what, name) in [("name", "w500"), ("alias", "The 500")] {
        c.bench_function(&format!("find_by_{what}"), |b| {
            b.iter(|| state.read().find(black_box(name)).is_some());
        });
    }
}

fn changing(c: &mut Criterion) {
    let state = State::new(view());
    let key = key(COUNT / 2);
    c.bench_function("change_a_property", |b| {
        b.iter(|| {
            let changed = state.change(&(), |now| {
                let mut next = now.clone();
                let done = next.edit(&key, |entry| entry.properties.play.pvp ^= true);
                Ok::<_, ()>((next, done))
            });
            changed.is_ok()
        });
    });
}

/// A world with 1,000 portals, one in every third chunk both ways.
fn with_portals() -> View {
    let mut view = view();
    let portals = (0..1000).map(|at| {
        let [x, z] = [at % 32, at / 32].map(|at| (at - 16) * 48 + 14);
        let area = BlockBox::new(BlockPos::new(x, 64, z), BlockPos::new(x + 3, 67, z));
        Portal::new(&format!("p{at}"), key(500), area, &view)
    });
    let portals: Vec<_> = portals.collect();
    view.change_portals(|all| *all = Portals::new(portals));
    view.run_portals(true);
    view
}

/// What a tick asks for 500 players who all run, spread over the portals, some of them through one.
#[allow(clippy::expect_used, reason = "a benchmark may stop")]
fn stepping(c: &mut Criterion) {
    let state = State::new(with_portals());
    // A step on foot, and one in fast flight.
    for (what, far) in [("run", 0.28), ("fly_fast", 3.0)] {
        let steps: Vec<_> = (0..PLAYERS)
            .map(|at| {
                let [x, z] = [at * 7919 % 1500 - 750, at * 6101 % 1500 - 750];
                let from = [f64::from(x) + 0.9, 65.0, f64::from(z) + 0.9];
                (from, [from[0] + far, 65.0, from[2] + far])
            })
            .collect();
        c.bench_function(&format!("500_players_{what}"), |b| {
            b.iter(|| {
                let view = state.read();
                let portals = view.portals_at(number(500)).expect("the portals");
                let entered = |(from, to): &&(_, _)| portals.passed(*from, *to).is_some();
                black_box(&steps).iter().filter(entered).count()
            });
        });
    }
}

criterion_group!(benches, asking, changing, stepping);
criterion_main!(benches);
