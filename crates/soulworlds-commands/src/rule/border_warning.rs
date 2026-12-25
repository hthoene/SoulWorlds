//! `/worlds worldborder warning`: when players are warned of the border.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::{Optional, Required};
use soulworlds_core::rule::border::Change;
use crate::kind::KnownWorld;
use super::border;
use crate::{Command, SoulWorlds, WORLDS};
use super::kinds::Time;
use soulkit::message::Message;
use soulworlds_core::name::Key;

arguments! {
    struct Input for SoulWorlds {
        what: Warning = Required(WHATS),
        value: i64 = Required(Time),
        world: Option<Key> = Optional(KnownWorld),
    }
}

#[derive(Clone, Copy, Debug)]
enum Warning {
    /// Blocks before it.
    Distance,
    /// The time until it reaches them.
    Time,
}

const WHATS: Choice<Warning> =
    Choice(&[(&["distance"], Warning::Distance), (&["time"], Warning::Time)]);

pub const COMMAND: Command = Command::new(&["worldborder warning"], border::NODE, |given, call| {
    let Input { what, value, world } = Input::read(given)?;
    let to = match what {
        Warning::Distance => Change::WarningBlocks(i32::try_from(value).unwrap_or(i32::MAX)),
        Warning::Time => Change::WarningTicks(value),
    };
    border::change(call, world, to, move |border, name| match what {
        Warning::Distance => Message::new("rule.border.warning-distance")
            .arg(name)
            .arg(border.warning_blocks.to_string()),
        Warning::Time => Message::new("rule.border.warning-time")
            .arg(name)
            .arg(border.warning_seconds.to_string()),
    })
})
.within(&WORLDS)
.text("rule.border-warning")
.takes(Input::PARAMS);
