//! `/worlds meta info`: the texts other plugins find at a world.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{LongSetting, Optional};
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::name::Key;

use super::info::line;
use super::meta_modify::NODE;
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
    &["meta info"],
    "soulworlds.core.meta.info",
    |given, call| {
        let Input {
            world,
            page,
            filter,
        } = Input::read(given)?;
        let world = world_of(call, world)?;
        let name = &*world.entry.name;
        let typed = look::typed_name(&call.own().view, &world);
        let can_change = call.may(NODE);
        let shown = |(key, text): (&str, &str)| {
            let mut label = Message::text(key).tone(Tone::Quiet);
            if can_change {
                let change = format!("/worlds meta modify {typed} set {key} ");
                label = label.tone(Tone::Accent).click(Click::Suggest(change));
            }
            let value = Message::text(text).tone(Tone::Value);
            (format!("{key} {text}"), line(label, value))
        };
        let list = List {
            title: Message::new("modify.meta.title").arg(name),
            lines: world.entry.meta.iter().map(shown).collect(),
            nothing: Message::new("modify.meta.nothing").arg(name),
            command: format!("/worlds meta info {typed}"),
            page,
            filter,
        };
        list.answer(call)
    },
)
.within(&WORLDS)
.text("modify.meta-info")
.takes(Input::PARAMS);
