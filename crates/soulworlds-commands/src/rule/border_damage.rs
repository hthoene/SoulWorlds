//! `/worlds worldborder damage`: what it costs to be outside the border.

use soulkit::arguments;
use soulkit::command::kind::{Choice, Decimal};
use soulkit::command::{Optional, Required};
use soulworlds_core::rule::border::Change;
use crate::kind::KnownWorld;
use super::border;
use crate::{Command, SoulWorlds, WORLDS};
use soulkit::message::Message;
use soulworlds_core::name::Key;

arguments! {
    struct Input for SoulWorlds {
        what: Damage = Required(WHATS),
        value: f64 = Required(Decimal(0.0, 1e9)),
        world: Option<Key> = Optional(KnownWorld),
    }
}

#[derive(Clone, Copy, Debug)]
enum Damage {
    /// Health per second for each block.
    Amount,
    /// Blocks outside that do not hurt.
    Buffer,
}

const WHATS: Choice<Damage> = Choice(&[(&["amount"], Damage::Amount), (&["buffer"], Damage::Buffer)]);

pub const COMMAND: Command = Command::new(&["worldborder damage"], border::NODE, |given, call| {
    let Input { what, value, world } = Input::read(given)?;
    let to = match what {
        Damage::Amount => Change::Damage(value),
        Damage::Buffer => Change::Buffer(value),
    };
    border::change(call, world, to, move |border, name| match what {
        Damage::Amount => Message::new("rule.border.damage")
            .arg(name)
            .arg(border::number(border.damage)),
        Damage::Buffer => Message::new("rule.border.buffer")
            .arg(border::number(border.buffer))
            .arg(name),
    })
})
.within(&WORLDS)
.text("rule.border-damage")
.takes(Input::PARAMS);
