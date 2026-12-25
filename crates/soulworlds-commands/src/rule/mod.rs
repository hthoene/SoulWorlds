//! Rules of the game and the border of a world, which the server keeps itself.

mod border;
mod kinds;

use soulkit::message::{Message, Tone};
use soulworlds_core::view::SEPARATE;

use crate::Command;

soulkit::area! {
    Command: border_add, border_center, border_damage, border_get, border_set, border_warning,
    gamerule_list, gamerule_reset, gamerule_set
}

/// That worlds share what they could each have, and what to do about it.
pub fn shared() -> Message {
    Message::new("rule.shared")
        .arg(Message::typed(SEPARATE))
        .tone(Tone::Quiet)
}
