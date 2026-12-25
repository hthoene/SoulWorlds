//! What worlds cost in memory, and that what handlers ask takes none. Alone in its program, because the
//! allocator counts for all threads.

mod worlds;

use alloc_counter::measure;
use soulkit::state::State;
use soulworlds_core::view::Rule;
use worlds::{COUNT, number, view};

#[global_allocator]
static ALLOC: alloc_counter::Counting = alloc_counter::Counting;

/// More than the worlds take.
const PLENTY: usize = 1 << 28;

#[test]
fn worlds_stay_small_and_questions_take_nothing() {
    // Taking a lot after giving them back raises the peak by so much less.
    let worlds = view();
    let (_, usage) = measure(|| {
        drop(worlds);
        Vec::<u8>::with_capacity(PLENTY)
    });
    let bytes = PLENTY - usage.peak_bytes;
    println!("{bytes} bytes for {COUNT} worlds");
    assert!(bytes < 1_000_000, "{bytes} bytes for {COUNT} worlds");

    let state = State::new(view());
    let ask = || {
        let view = state.read();
        assert!(view.rules(number(500)).has(Rule::NoFighting));
        assert!(view.at(number(500)).is_some() && view.at(number(501)).is_none());
    };
    // The first question of a thread prepares reading the state.
    ask();
    let ((), usage) = measure(ask);
    assert_eq!(usage.allocations, 0);
}
