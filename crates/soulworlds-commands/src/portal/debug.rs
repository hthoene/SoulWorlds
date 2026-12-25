//! `/worlds portals debug`: portals tell what they are instead of working.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::command::kind::SWITCH;
use soulkit::message::Message;

use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        on: Option<bool> = Optional(SWITCH),
    }
}

pub const COMMAND: Command = Command::new(
    &["portals debug", "p debug"],
    "soulworlds.portal.debug",
    |given, call| {
        let wanted = Input::read(given)?.on;
        let is_on = call.own().portals.debug(call.player()?, wanted);
        Ok(Message::new(if is_on {
            "portal.debug.on"
        } else {
            "portal.debug.off"
        })
        .into())
    },
)
.within(&WORLDS)
.text("portal.debug")
.takes(Input::PARAMS);
