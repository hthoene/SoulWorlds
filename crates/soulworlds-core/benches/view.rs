//! Speed of what handlers ask and of changes, with 1,000 worlds.

#[path = "../tests/worlds/mod.rs"]
mod worlds;

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use soulkit::state::State;
use soulworlds_core::view::Rule;
use worlds::{COUNT, key, number, view};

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

criterion_group!(benches, asking, changing);
criterion_main!(benches);
