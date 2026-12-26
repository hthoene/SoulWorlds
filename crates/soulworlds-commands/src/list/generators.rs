//! `/worlds generators`: what can make the terrain of a world.

use std::collections::BTreeSet;

use soulkit::arguments;
use soulkit::command::LongSetting;
use soulkit::command::kind::PAGE;
use soulkit::message::{Message, Tone};
use soulworlds_core::view::View;
use soulworlds_core::world::SINGLE_BIOME;

use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS};

/// The server's own, by what stands for them in an entry.
pub const OWN: [(&str, &str); 5] = [
    ("normal", "list.generators.normal"),
    ("flat", "list.generators.flat"),
    ("amplified", "list.generators.amplified"),
    ("large_biomes", "list.generators.large-biomes"),
    ("void", "list.generators.void"),
];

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
    let line = |name: &str, about| {
        let about = Message::new(about);
        let line = Message::dotted([Message::text(name).tone(Tone::Value), about]);
        (name.to_owned(), line)
    };
    let mut lines: Vec<_> = OWN.iter().map(|(name, about)| line(name, *about)).collect();
    // The server does not tell which ones plugins have registered.
    let used = in_use(&call.own().view);
    lines.extend(used.into_iter().map(|used| line(used, "list.generators.used")));
    lines.push((String::new(), Message::new("list.generators.others")));
    let list = List {
        title: Message::new("list.generators.title"),
        lines,
        nothing: Message::new("list.generators.others"),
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
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_names_the_servers_own_and_those_in_use() {
        let town = Town::new("generators", &["a", "b", "c"]);
        for name in ["a", "b"] {
            town.edit(name, |entry| entry.generator = "Terra:overworld".into());
        }
        town.edit("c", |entry| entry.generator = "void".into());
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let told = typed("/worlds generators");
        assert_eq!(told.len(), 8, "{told:?}");
        assert_eq!(told[5], "void · nothing at all");
        assert_eq!(told[6], "Terra:overworld · of a plugin, in use here");
        assert_eq!(typed("/worlds generators --filter terra").len(), 2);
    }
}
