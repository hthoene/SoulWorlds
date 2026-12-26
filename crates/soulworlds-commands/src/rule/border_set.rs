//! `/worlds worldborder set`: makes the border so wide.

use soulkit::arguments;
use soulkit::command::kind::Decimal;
use soulkit::command::{Optional, Required};
use soulworlds_core::rule::border::{Change, WIDEST};
use crate::kind::KnownWorld;
use super::border;
use crate::{Command, SoulWorlds, WORLDS};
use super::kinds::Time;
use soulworlds_core::name::Key;

arguments! {
    struct Input for SoulWorlds {
        size: f64 = Required(Decimal(1.0, WIDEST)),
        time: Option<i64> = Optional(Time),
        world: Option<Key> = Optional(KnownWorld),
    }
}

pub const COMMAND: Command = Command::new(&["worldborder set"], border::NODE, |given, call| {
    let Input { size, time, world } = Input::read(given)?;
    border::change(call, world, Change::Set(size, time.unwrap_or(0)), border::width)
})
.within(&WORLDS)
.text("rule.border-set")
.takes(Input::PARAMS);
