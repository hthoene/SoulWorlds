//! `docs/reference.md`: written from the descriptions of everything, and compared with them.

use std::fmt::Write as _;

use soulkit::testing::Reference;
use soulworlds_core::settings::Settings;
use soulworlds_core::world::property::{self, Properties};

use crate::testing::english;
use crate::{COMMANDS, Command, admin, list, modify, world};

/// The areas of [`COMMANDS`] in the order of the page.
const AREAS: [(&str, &str, &[&Command]); 4] = [
    ("Worlds", "", world::COMMANDS),
    ("Lists", "", list::COMMANDS),
    ("Properties", PROPERTIES, modify::COMMANDS),
    ("Administration", "", admin::COMMANDS),
];

const PROPERTIES: &str = "Each world has its own. [Below](#properties-of-worlds) is what there is.";

const ABOUT: &str = "\
Every command, permission and setting of SoulWorlds. How they work together is in the
[specification](specification.md), also what is still to come.

`<name>` has to be typed, `[name]` can be left out.";

const PERMISSIONS: &str = "Operators have all of them, nobody else has any.";

/// Permissions besides those of the commands themselves.
const EXTRA: &[(&str, &str)] = &[];

const SETTINGS: &str = "They are in `plugins/soulworlds/config.toml`.";

/// A table of all properties, in the order of `/worlds info`.
fn properties() -> String {
    let mut table = "\
`/worlds modify [world] set <property> <value>` changes one, `add` and `remove` change a list, and
`reset` takes the default again. They are in `plugins/soulworlds/worlds.toml`.

| Property | Default | What it does |
|---|---|---|
"
    .to_owned();
    for property in property::all() {
        let default = match property.get(&Properties::default()) {
            default if default.is_empty() => String::new(),
            default => format!("`{default}`"),
        };
        let about = property.about.split_whitespace().collect::<Vec<_>>();
        let name = property.name();
        writeln!(table, "| `{name}` | {default} | {} |", about.join(" ")).unwrap();
    }
    table
}

#[test]
fn the_reference_is_up_to_date() {
    let listed: usize = AREAS.iter().map(|(_, _, commands)| commands.len()).sum();
    assert_eq!(listed, COMMANDS.concat().len(), "an area is missing");

    let english = english();
    let mut page = Reference::new("Reference", ABOUT, &english);
    for (title, about, commands) in AREAS {
        page.section(title, about);
        page.commands(commands.iter().copied());
    }
    page.section("Properties of worlds", &properties());
    page.section("Permissions", PERMISSIONS);
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    page.permissions(COMMANDS, EXTRA, "soulworlds", format!("{root}/crates"));
    page.section("Settings", SETTINGS);
    page.settings::<Settings>();
    page.check(format!("{root}/docs/reference.md"));
}
