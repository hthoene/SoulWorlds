//! `/worlds portals list`: all portals, those of a world, or those that fit a filter.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{LongSetting, Optional};
use soulkit::message::Message;

use super::kinds::{Which, WorldOrFilter};
use super::{does, shown, world_of};
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        which: Option<Which> = Optional(WorldOrFilter),
        number: Option<usize> = Optional(PAGE),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(
    &["portals list", "p list"],
    "soulworlds.portal.list",
    |given, call| {
        let given = Input::read(given)?;
        let view = &call.own().view;
        let mut command = "/worlds portals list".to_owned();
        let mut only = None;
        let mut filter = given.filter;
        match given.which {
            Some(Which::In(world)) => {
                command = format!("{command} {}", world.as_str());
                only = Some(world);
            }
            Some(Which::Like(like)) => filter = filter.or(Some(like)),
            None => {}
        }
        let portals = view.portals().all().iter();
        let portals = portals.filter(|one| only.as_ref().is_none_or(|only| one.world == *only));
        let lines = portals.map(|portal| {
            let world = look::name(view, &portal.world);
            let text = format!("{} {world} {}", portal.name, portal.rules.action);
            let mut parts = vec![shown(portal), world_of(view, portal), does(portal)];
            if portal.is_gone(view) {
                parts.push(Message::new("portal.gone"));
            }
            (text, Message::dotted(parts))
        });
        let list = List {
            title: Message::new("portal.title"),
            lines: lines.collect(),
            nothing: Message::new("portal.nothing"),
            command,
            page: given.page.or(given.number),
            filter,
        };
        list.answer(call)
    },
)
.within(&WORLDS)
.text("portal.list")
.takes(Input::PARAMS);
