//! `/worlds entity-spawn-config info`: which beings appear in a world.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{LongSetting, Optional};
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::name::Key;
use soulworlds_core::world::property::Spawn;

use super::NODE;
use super::spawn_modify::value;
use crate::kind::{KnownWorld, world_of};
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(
    &["entity-spawn-config info"],
    "soulworlds.core.entityspawnconfig.info",
    |given, call| {
        let Input {
            world,
            page,
            filter,
        } = Input::read(given)?;
        let world = world_of(call, world)?;
        let typed = look::typed_name(&call.own().view, &world);
        let can_change = call.may(NODE);
        let mut lines = Vec::new();
        for (beings, spawn) in world.entry.properties.spawning.iter() {
            let kind = beings.word();
            for property in Spawn::PROPERTIES {
                let name = property.name();
                let mut label = Message::text(&*name).tone(Tone::Quiet);
                if can_change {
                    let change =
                        format!("/worlds entity-spawn-config modify {typed} {kind} set {name} ");
                    label = label.tone(Tone::Accent).click(Click::Suggest(change));
                }
                let label = label.hover(Message::text(property.about.trim()));
                let line = Message::new("being.spawn.line")
                    .arg(kind)
                    .arg(label)
                    .arg(value(property, spawn));
                lines.push((format!("{kind} {name} {}", property.get(spawn)), line));
            }
        }
        let list = List {
            title: Message::new("being.spawn.title").arg(&*world.entry.name),
            lines,
            // There is always something but for what a filter leaves.
            nothing: Message::new("kind.unknown-here").arg(&*world.entry.name),
            command: format!("/worlds entity-spawn-config info {typed}"),
            page,
            filter,
        };
        list.answer(call)
    },
)
.within(&WORLDS)
.text("being.spawn-info")
.takes(Input::PARAMS);
