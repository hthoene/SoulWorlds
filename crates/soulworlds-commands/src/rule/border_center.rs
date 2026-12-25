//! `/worlds worldborder center`: moves the centre of the border.

use soulkit::arguments;
use soulkit::command::kind::Decimal;
use soulkit::command::{Optional, Required};
use soulworlds_core::rule::border::{Change, FARTHEST};
use crate::kind::KnownWorld;
use super::border;
use crate::{Command, SoulWorlds, WORLDS};
use soulkit::message::Message;
use soulworlds_core::name::Key;

arguments! {
    struct Input for SoulWorlds {
        x: f64 = Required(Decimal(-FARTHEST, FARTHEST)),
        z: f64 = Required(Decimal(-FARTHEST, FARTHEST)),
        world: Option<Key> = Optional(KnownWorld),
    }
}

pub const COMMAND: Command = Command::new(&["worldborder center"], border::NODE, |given, call| {
    let Input { x, z, world } = Input::read(given)?;
    border::change(call, world, Change::Center([x, z]), |border, name| {
        let [x, z] = border.center.map(border::number);
        Message::new("rule.border.center").arg(name).arg(x).arg(z)
    })
})
.within(&WORLDS)
.text("rule.border-center")
.takes(Input::PARAMS);
