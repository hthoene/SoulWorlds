//! `/worlds whoall`: everybody in the game by world.

use std::collections::BTreeMap;

use soulkit::arguments;
use soulkit::command::LongSetting;
use soulkit::command::kind::PAGE;
use soulkit::message::Message;

use super::named;
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(&["whoall"], "soulworlds.core.who.all", |given, call| {
    let Input { page, filter } = Input::read(given)?;
    let seen = call.own();
    let mut worlds: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for person in seen.server.people(call.sender()) {
        worlds.entry(person.world).or_default().push(person.name);
    }
    let lines = worlds.into_iter().map(|(key, mut names)| {
        names.sort_unstable();
        let world = look::name(&seen.view, &key);
        let text = format!("{world} {}", names.join(" "));
        (text, Message::new("list.who.in").arg(world).arg(named(&names)))
    });
    let list = List {
        title: Message::new("list.whoall.title"),
        lines: lines.collect(),
        nothing: Message::new("list.whoall.nobody"),
        command: "/worlds whoall".to_owned(),
        page,
        filter,
    };
    list.answer(call)
})
.within(&WORLDS)
.text("list.whoall")
.takes(Input::PARAMS);
