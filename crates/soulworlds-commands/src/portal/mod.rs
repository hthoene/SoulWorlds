//! Boxes that do something with whoever enters them.

mod kinds;

use soulkit::command::{Call, Failure, Sender};
use soulkit::message::{Click, Message, Tone};
use soulkit::pos::BlockBox;
use soulworlds_core::destination::Reader;
use soulworlds_core::portal::action::check;
use soulworlds_core::portal::{ActionType, Portal, Selected, area_text};
use soulworlds_core::view::View;

use crate::{SoulWorlds, admin, look};

soulkit::area! { crate::Command: config, create, debug, info, list, modify, remove, select, wand }

/// How a command changes portals.
type Edit<'a> = &'a mut dyn FnMut(&mut View) -> Result<(), Message>;

/// Changes portals, unless their file cannot be read.
fn change(call: &Call<'_, SoulWorlds>, edit: Edit<'_>) -> Result<(), Message> {
    let mut done = Err(Message::new("portal.closed"));
    call.own().change(call.sender(), &mut |view| {
        if !view.portals().is_closed {
            done = edit(view);
        }
    });
    done
}

/// The portal a command is about: the one that was named, or the one the player has selected.
fn one(call: &Call<'_, SoulWorlds>, named: Option<Portal>) -> Result<Portal, Message> {
    if let Some(portal) = named {
        return Ok(portal);
    }
    let Sender::Player(player) = call.sender() else {
        return Err(Message::new("portal.name-one"));
    };
    let chosen = call.own().portals.chosen(player);
    let portal = chosen.and_then(|name| call.own().view.portals().find(&name).cloned());
    portal.ok_or_else(|| Message::new("portal.name-or-select"))
}

/// The box a player has selected, if it can become a portal.
fn selected(call: &Call<'_, SoulWorlds>) -> Result<Selected, Message> {
    let own = call.own();
    let selected = match &own.through.area {
        Some(named) => named.clone(),
        None => own.portals.selected(call.player()?)?,
    };
    fits(&own.view, selected)
}

/// Whether there is a world a portal can be made in.
fn fits(view: &View, (world, area): Selected) -> Result<Selected, Message> {
    if view.get(&world).is_none() {
        return Err(Message::new("kind.unknown-here").arg(world.short()));
    }
    Ok((world, area))
}

/// Asks before a very large box becomes a portal.
fn ask_if_large(call: &Call<'_, SoulWorlds>, name: &str, area: &BlockBox) -> Result<(), Failure> {
    let settings = &call.own().view.settings;
    let volume = area.volume();
    if volume <= u64::from(settings.portals.portal_creation.ask_above) {
        return Ok(());
    }
    let why = Message::new("portal.large").arg(volume);
    call.confirm(admin::question(settings, why, (name, area_text(area))))
}

/// Whether a portal of this kind could do this.
fn check_action(
    call: &Call<'_, SoulWorlds>,
    kind: ActionType,
    action: &str,
) -> Result<(), Message> {
    kinds::reading(call.caller(), |reader: &Reader<'_>| {
        check(kind, action, reader)
    })
}

/// Its name, which can be clicked to go there.
fn shown(portal: &Portal) -> Message {
    let go = Click::Suggest(format!("/worlds tp p:{}", portal.name));
    Message::text(&*portal.name).tone(Tone::Accent).click(go)
}

/// What it does, in words.
pub fn does(portal: &Portal) -> Message {
    let action = &*portal.rules.action;
    if action.is_empty() {
        return Message::new("portal.does.nothing").tone(Tone::Quiet);
    }
    let key = match portal.rules.action_type {
        ActionType::Destination => "portal.does.destination",
        ActionType::Command => "portal.does.command",
        ActionType::Server => "portal.does.server",
    };
    Message::new(key).arg(action)
}

/// The world of a portal, and whether it is gone.
fn world_of(view: &View, portal: &Portal) -> Message {
    let name = Message::text(look::name(view, &portal.world));
    if portal.is_gone(view) {
        name.tone(Tone::Error)
    } else {
        name
    }
}

#[cfg(test)]
mod tests;
