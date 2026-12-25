//! `/worlds anchor set`: gives a place a name.

use soulkit::arguments;
use soulkit::command::{Optional, Required};
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::anchor::Anchor;
use soulworlds_core::destination::Place;

use super::coordinates;
use super::kinds::{NewAnchor, OnePlace, place_of};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        name: String = Required(NewAnchor),
        location: Option<Place> = Optional(OnePlace),
    }
}

pub const COMMAND: Command = Command::new(
    &["anchor set"],
    "soulworlds.core.anchor.create",
    |given, call| {
        let Input { name, location } = Input::read(given)?;
        let place = place_of(call.caller(), location)?;
        let mut is_closed = false;
        call.own().server.change(call.sender(), &mut |view| {
            is_closed = view.anchors.is_closed;
            if !is_closed {
                let anchor = Anchor::new(&name, place.clone(), view);
                view.anchors.set(anchor);
            }
        });
        if is_closed {
            return Err(Message::new("travel.anchor.closed").into());
        }
        let shown = Message::text(&*name)
            .tone(Tone::Accent)
            .click(Click::Suggest(format!("/worlds tp a:{name}")));
        Ok(Message::new("travel.anchor.set")
            .arg(shown)
            .arg(coordinates(place.at))
            .arg(look::name(&call.own().view, &place.world))
            .into())
    },
)
.within(&WORLDS)
.text("travel.anchor.set-command")
.takes(Input::PARAMS);
