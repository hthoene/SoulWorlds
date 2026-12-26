//! `/worlds portals info`: what is known about a portal, and its properties.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::portal::{Portal, Rules, area_text};

use super::kinds::OnePortal;
use super::{one, world_of};
use crate::modify::line;
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        portal: Option<Portal> = Optional(OnePortal),
    }
}

pub const COMMAND: Command = Command::new(
    &["portals info", "p info"],
    "soulworlds.portal.info",
    |given, call| {
        let portal = one(call, Input::read(given)?.portal)?;
        let can_change = call.may(super::modify::NODE);
        let label = |name: &str, about: Option<&str>| {
            let mut label = Message::text(name).tone(Tone::Quiet);
            if can_change {
                let change = format!("/worlds portals modify {} {name} ", portal.name);
                label = label.tone(Tone::Accent).click(Click::Suggest(change));
            }
            match about {
                Some(about) => label.hover(Message::text(about.trim())),
                None => label,
            }
        };
        let fact = |key, value| line(Message::new(key).tone(Tone::Quiet), value);
        let mut lines = vec![
            Message::text(&*portal.name).heading(),
            fact("portal.info.world", world_of(&call.own().view, &portal)),
            line(label("location", None), Message::text(area_text(&portal.area))),
            fact("portal.info.blocks", Message::text(portal.area.volume().to_string())),
        ];
        if portal.is_gone(&call.own().view) {
            lines.push(Message::new("portal.gone"));
        }
        if let Some(filling) = portal.filling {
            lines.push(fact("portal.info.filling", Message::text(filling.word())));
        }
        lines.extend(Rules::PROPERTIES.iter().map(|property| {
            let value = look::text(property.get(&portal.rules));
            line(label(&property.name(), Some(property.about)), value)
        }));
        Ok(lines.into())
    },
)
.within(&WORLDS)
.text("portal.info")
.takes(Input::PARAMS);
