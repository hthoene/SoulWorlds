//! `/worlds gamerule list`: the rules of the game in a world.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{LongSetting, Optional};
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::name::Key;

use super::gamerule_set::NODE;
use crate::kind::{KnownWorld, open_world_of};
use crate::modify::line;
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look, rule};

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(
    &["gamerule list"],
    "soulworlds.core.gamerule.list",
    |given, call| {
        let Input {
            world,
            page,
            filter,
        } = Input::read(given)?;
        let world = open_world_of(call, world)?;
        let (view, server) = (&call.own().view, &call.own().server);
        let typed = look::typed_name(view, &world);
        let can_change = call.may(NODE);
        let shared = (!view.has_values(&world.entry.key)).then(|| (String::new(), rule::shared()));
        let mut lines: Vec<_> = shared.into_iter().collect();
        for one in server.game_rules().iter() {
            let Some(value) = server.game_rule(&world.entry.key, one) else {
                continue;
            };
            let mut label = Message::text(&*one.name).tone(Tone::Quiet);
            if can_change {
                let change = Click::Suggest(format!("/worlds gamerule set {} ", one.name));
                label = label.tone(Tone::Accent).click(change);
            }
            let label = label.hover(Message::new("rule.game.default").arg(&*one.default));
            let text = format!("{} {value}", one.name);
            lines.push((text, line(label, Message::text(value).tone(Tone::Value))));
        }
        let list = List {
            title: Message::new("rule.game.title").arg(&*world.entry.name),
            lines,
            nothing: Message::new("kind.unknown-here").arg(&*world.entry.name),
            command: format!("/worlds gamerule list {typed}"),
            page,
            filter,
        };
        list.answer(call)
    },
)
.within(&WORLDS)
.text("rule.gamerule-list")
.takes(Input::PARAMS);
