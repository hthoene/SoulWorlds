//! `/worlds anchor list`: the places with names.

use soulkit::arguments;
use soulkit::command::LongSetting;
use soulkit::command::kind::PAGE;
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::anchor::Anchor;

use super::coordinates;
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(
    &["anchor list"],
    "soulworlds.core.anchor.list",
    |given, call| {
        let Input { page, filter } = Input::read(given)?;
        let view = &call.own().view;
        let line = |anchor: &Anchor| {
            let (name, world) = (&*anchor.name, look::name(view, &anchor.place.world));
            let text = format!("{name} {world}");
            let go = Click::Suggest(format!("/worlds tp a:{name}"));
            let mut parts = vec![
                Message::text(name).tone(Tone::Accent).click(go),
                Message::text(world),
                Message::text(coordinates(anchor.place.at)),
            ];
            if anchor.is_lost(view) {
                parts.push(Message::new("travel.anchor.gone").tone(Tone::Error));
            }
            (text, Message::dotted(parts))
        };
        let list = List {
            title: Message::new("travel.anchor.title"),
            lines: view.anchors.all().iter().map(|one| line(one)).collect(),
            nothing: Message::new("travel.anchor.none"),
            command: "/worlds anchor list".to_owned(),
            page,
            filter,
        };
        list.answer(call)
    },
)
.within(&WORLDS)
.text("travel.anchor.list-command")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};
    use soulworlds_core::world::Identity;

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn anchors_are_set_listed_and_deleted() {
        let town = Town::new("anchors", &["Arena"]);
        town.edit("arena", |world| world.identity = Some(Identity(1)));
        let typed = |line: &str| {
            let anna = Somebody::player(town.seen());
            type_line(COMMANDS, line, &anna, &english()).lines
        };
        assert_eq!(typed("/worlds anchor list"), ["There are no anchors yet."]);
        assert_eq!(typed("/worlds anchor set Hub"), ["The anchor Hub is at 10.5, 64, -4.5 in overworld."]);
        assert_eq!(
            typed("/worlds anchor set hall arena:1,2,3"),
            ["The anchor hall is at 1, 2, 3 in Arena."]
        );
        assert!(typed("/worlds anchor set a:b")[0].starts_with("The name of an anchor"));
        town.edit("arena", |world| world.identity = Some(Identity(2)));
        assert_eq!(
            typed("/worlds anchor list"),
            ["Anchors", "hall · Arena · 1, 2, 3 · its world is gone", "Hub · overworld · 10.5, 64, -4.5"]
        );
        assert_eq!(typed("/wtp a:hub"), [""; 0]);
        assert_eq!(town.asked(), ["Anna a Hub"]);
        assert_eq!(typed("/worlds anchor delete HALL"), ["The anchor hall is gone."]);
        assert_eq!(typed("/worlds anchor delete hall")[0], "There is no anchor hall.");
    }
}
