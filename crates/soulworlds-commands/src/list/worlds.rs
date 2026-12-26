//! `/worlds list`: all worlds, loaded or not.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::{LongSetting, LongSwitch};
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::view::World;

use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look, modify};

arguments! {
    struct Input for SoulWorlds {
        raw: bool = LongSwitch("raw", None),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(&["list"], "soulworlds.core.list.worlds", |given, call| {
    let Input { raw, page, filter } = Input::read(given)?;
    let view = &call.own().view;
    let can_open = call.may(modify::INFO);
    let line = |world: &World| {
        let entry = &world.entry;
        let name = if raw { entry.name.to_string() } else { look::alias(entry) };
        let text = format!("{name} {} {}", entry.name, entry.environment.word());
        let mut shown = Message::text(name).tone(Tone::Value);
        if can_open {
            let info = format!("/worlds info {}", look::typed_name(view, world));
            shown = shown.tone(Tone::Accent).click(Click::Run(info));
        }
        let mut parts = vec![shown, Message::new(look::kind(entry.environment))];
        if !world.is_open() {
            parts.push(look::status(&world.status));
        }
        if entry.properties.look.hidden {
            parts.push(Message::new("list.worlds.hidden"));
        }
        (text, Message::dotted(parts))
    };
    let worlds = view.worlds().iter();
    let list = List {
        title: Message::new("list.worlds.title"),
        lines: worlds
            .filter(|world| look::is_shown(world, call.caller()))
            .map(line)
            .collect(),
        nothing: Message::new("list.worlds.none"),
        command: format!("/worlds list{}", if raw { " --raw" } else { "" }),
        page,
        filter,
    };
    list.answer(call)
})
.within(&WORLDS)
.text("list.worlds")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};
    use soulworlds_core::view::{Status, Why};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_shows_aliases_states_and_what_fits() {
        let town = Town::new("list", &["Arena", "lobby", "mine_nether"]);
        town.edit("arena", |entry| entry.properties.look.alias = "&aThe &lArena".into());
        town.open("lobby", 1);
        town.edit("lobby", |entry| entry.properties.look.hidden = true);
        let why = soulkit::message::Message::text("no folder");
        town.set("mine_nether", Status::Unloaded(Why::Failed(why.into())));
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let anna = Somebody::player(town.seen());
        assert_eq!(
            typed("/worlds list", &anna),
            [
                "Worlds",
                "The Arena · normal · not loaded",
                "lobby · normal · hidden",
                "mine_nether · Nether · cannot be loaded: no folder",
            ]
        );
        assert_eq!(typed("/worlds list --raw --filter ^are", &anna)[1..], ["Arena · normal · not loaded"]);
        assert_eq!(typed("/worlds list --filter x", &anna), ["Nothing fits “x”."]);
        let ben = Somebody::player(town.seen()).without("soulworlds.core.modify");
        assert_eq!(typed("/worlds list", &ben).len(), 3);
        town.configure("world.enforce-access", "true");
        let ben = Somebody::player(town.seen())
            .without("soulworlds.core.modify")
            .without("soulworlds.access.arena");
        assert_eq!(typed("/worlds list", &ben).len(), 2);
        town.configure("world.enforce-access", "false");
        town.claim("plots", "ar*");
        let anna = Somebody::player(town.seen());
        assert_eq!(typed("/worlds list", &anna).len(), 3);
    }

    #[test]
    fn the_chat_has_pages_and_the_console_has_not() {
        let names: Vec<_> = (0..20).map(|number| format!("w{number:02}")).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let town = Town::new("list-pages", &names);
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let anna = Somebody::player(town.seen());
        let told = typed("/worlds list --page 2 --filter w", &anna);
        assert_eq!((told.len(), &*told[0]), (10, "Worlds · page 2 of 3"));
        assert_eq!(told[9], "‹ previous page · next page ›");
        assert_eq!(typed("/worlds list -p 4", &anna)[0], "The last page is 3.");
        let console = Somebody::console(town.seen());
        assert_eq!(typed("/worlds list", &console).len(), 21);
        assert_eq!(typed("/worlds list --page 3", &console).len(), 6);
    }
}
