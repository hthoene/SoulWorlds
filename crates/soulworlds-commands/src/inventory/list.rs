//! `/worlds inventories list`: all groups.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{LongSetting, Optional};
use soulkit::message::Message;
use soulworlds_core::group::Worlds;
use soulworlds_core::named::Named as _;

use super::{shares, shown, worlds_of};
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        number: Option<usize> = Optional(PAGE),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories list", "inv list"],
    "soulworlds.inventories.list",
    |given, call| {
        let given = Input::read(given)?;
        let groups = call.own().view.groups().all().iter();
        let lines = groups.map(|group| {
            let worlds: Vec<_> = group.worlds.iter().map(Worlds::text).collect();
            let text = format!("{} {}", group.name(), worlds.join(" "));
            let parts = [shown(group), worlds_of(group), shares(group.shares)];
            (text, Message::dotted(parts))
        });
        let list = List {
            title: Message::new("inventory.list.title"),
            lines: lines.collect(),
            nothing: Message::new("inventory.list.nothing"),
            command: "/worlds inventories list".to_owned(),
            page: given.page.or(given.number),
            filter: given.filter,
        };
        list.answer(call)
    },
)
.within(&WORLDS)
.text("inventory.list")
.takes(Input::PARAMS);
