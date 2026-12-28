//! `/worlds generators`: what can make the terrain of a world.

use std::collections::BTreeSet;

use soulkit::arguments;
use soulkit::command::LongSetting;
use soulkit::command::kind::PAGE;
use soulkit::message::{Message, Tone};
use soulworlds_core::view::View;
use soulworlds_core::world::SINGLE_BIOME;

use crate::pages::{Filter, List, OneFilter};
use crate::seen::{Registered, Seen};
use crate::{Command, SoulWorlds, WORLDS};

/// The server's own, by what stands for them in an entry.
pub const OWN: [(&str, &str); 5] = [
    ("normal", "list.generators.normal"),
    ("flat", "list.generators.flat"),
    ("amplified", "list.generators.amplified"),
    ("large_biomes", "list.generators.large-biomes"),
    ("void", "list.generators.void"),
];

/// The one of the layer for Bukkit plugins. It is registered for all of them, and typed with the name
/// of one.
pub const BUKKIT: &str = "plugin:bukkit";

/// Those that plugins have registered, but for the one of the layer for Bukkit plugins.
pub fn registered(own: &Seen) -> impl Iterator<Item = Registered> {
    let all = own.server.generators().into_iter();
    all.filter(|one| one.name != BUKKIT)
}

/// Those of plugins and dimensions that known worlds have.
pub fn in_use(view: &View) -> BTreeSet<&str> {
    let used = view.worlds().iter().map(|world| &*world.entry.generator);
    let own = OWN.map(|(own, _)| own);
    used.filter(|used| !used.is_empty() && *used != SINGLE_BIOME && !own.contains(used))
        .collect()
}

arguments! {
    struct Input for SoulWorlds {
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(&["generators"], "soulworlds.core.generator", |given, call| {
    let Input { page, filter } = Input::read(given)?;
    let line = |name: &str, about: Message| {
        let line = Message::dotted([Message::text(name.to_owned()).tone(Tone::Value), about]);
        (name.to_owned(), line)
    };
    let own = OWN.iter().map(|(name, about)| line(name, Message::new(*about)));
    let mut lines: Vec<_> = own.collect();
    let all = call.own().server.generators();
    for one in &all {
        let of = |about| Message::new(about).arg(Message::text(one.plugin.clone()));
        lines.push(if one.name == BUKKIT {
            line("bukkit:<plugin>", of("list.generators.bukkit"))
        } else {
            line(&one.name, of("list.generators.registered"))
        });
    }
    let used = in_use(&call.own().view).into_iter();
    let used = used.filter(|used| all.iter().all(|one| one.name != *used));
    lines.extend(used.map(|used| line(used, Message::new("list.generators.used"))));
    let list = List {
        title: Message::new("list.generators.title"),
        lines,
        // The server's own are always there.
        nothing: Message::new("list.generators.title"),
        command: "/worlds generators".to_owned(),
        page,
        filter,
    };
    list.answer(call)
})
.within(&WORLDS)
.text("list.generators")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_names_the_servers_own_those_of_plugins_and_those_in_use() {
        let town = Town::new("generators", &["a", "b", "c"]);
        for name in ["a", "b"] {
            town.edit(name, |entry| entry.generator = "Terra:overworld".into());
        }
        town.edit("c", |entry| entry.generator = "void".into());
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let told = typed("/worlds generators");
        assert_eq!(told.len(), 9, "{told:?}");
        assert_eq!(told[5], "void · nothing at all");
        assert_eq!(told[6], "plugin:sky · of the plugin skylands");
        assert!(told[7].starts_with("bukkit:<plugin> · "), "{told:?}");
        assert_eq!(told[8], "Terra:overworld · of a plugin, in use here");
        assert_eq!(typed("/worlds generators --filter terra").len(), 2);
        town.edit("a", |entry| entry.generator = "plugin:sky".into());
        assert_eq!(typed("/worlds generators").len(), 9);
        let offered = complete_line(COMMANDS, "/worlds create d normal --generator p", &anna);
        assert_eq!(offered, ["/worlds create d normal --generator plugin:sky"]);
    }
}
