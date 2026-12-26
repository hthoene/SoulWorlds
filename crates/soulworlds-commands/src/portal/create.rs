//! `/worlds portals create`: makes the selected box a portal.

use soulkit::arguments;
use soulkit::command::{Optional, Required, Sender};
use soulkit::message::Message;
use soulworlds_core::portal::Portal;

use super::kinds::{NewPortal, TypedDestination};
use super::{ask_if_large, change, does, selected, shown};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        name: String = Required(NewPortal),
        destination: Option<String> = Optional(TypedDestination),
    }
}

pub const COMMAND: Command = Command::new(
    &["portals create", "p create"],
    "soulworlds.portal.create",
    |given, call| {
        let Input { name, destination } = Input::read(given)?;
        let (world, area) = selected(call)?;
        ask_if_large(call, &name, &area)?;
        let mut portal = Portal::new(&name, world, area, &call.own().view);
        portal.rules.action = destination.unwrap_or_default().into();
        let player = match call.sender() {
            Sender::Player(player) => Some(player),
            _ => None,
        };
        let owner = player.and_then(|player| call.caller().player_name(player));
        portal.rules.owner = owner.unwrap_or_default().into();
        change(call, &mut |view| {
            view.change_portals(|all| {
                if all.find(&name).is_some() {
                    return Err(Message::new("portal.exists").arg(&*name));
                }
                all.set(portal.clone());
                Ok(())
            })
        })?;
        if let Some(player) = player.filter(|_| call.own().through.trial.is_none()) {
            call.own().portals.choose(player, &portal);
        }
        let made = Message::new("portal.created")
            .arg(shown(&portal))
            .arg(look::name(&call.own().view, &portal.world))
            .arg(area.volume());
        let next = if portal.rules.action.is_empty() {
            Message::new("portal.created.next").arg("/worlds portals modify destination")
        } else {
            does(&portal)
        };
        Ok(vec![made, next].into())
    },
)
.within(&WORLDS)
.text("portal.create")
.takes(Input::PARAMS);
