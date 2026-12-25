//! `/worlds portals select`: chooses the portal the next commands are about.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::message::Message;
use soulworlds_core::portal::Portal;

use super::kinds::OnePortal;
use super::{one, shown};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        portal: Option<Portal> = Optional(OnePortal),
    }
}

pub const COMMAND: Command = Command::new(
    &["portals select", "p select"],
    "soulworlds.portal.select",
    |given, call| {
        let player = call.player()?;
        let portals = &call.own().portals;
        let Some(portal) = Input::read(given)?.portal else {
            let chosen = one(call, None)?;
            return Ok(Message::new("portal.selected").arg(shown(&chosen)).into());
        };
        portals.choose(player, &portal);
        Ok(Message::new("portal.selected").arg(shown(&portal)).into())
    },
)
.within(&WORLDS)
.text("portal.select")
.takes(Input::PARAMS);
