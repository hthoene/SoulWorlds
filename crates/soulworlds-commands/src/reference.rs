//! `docs/reference.md`: written from the descriptions of everything, and compared with them.

use soulkit::testing::Reference;
use soulworlds_core::settings::Settings;

use crate::tests::english;
use crate::{COMMANDS, Command, admin};

/// The areas of [`COMMANDS`] in the order of the page.
const AREAS: [(&str, &str, &[&Command]); 1] = [("Administration", "", admin::COMMANDS)];

const ABOUT: &str = "\
Every command, permission and setting of SoulWorlds. How they work together is in the
[specification](specification.md), also what is still to come.

`<name>` has to be typed, `[name]` can be left out.";

const PERMISSIONS: &str = "Operators have all of them, nobody else has any.";

/// Permissions besides those of the commands themselves.
const EXTRA: &[(&str, &str)] = &[];

const SETTINGS: &str = "They are in `plugins/soulworlds/config.toml`.";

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
    page.section("Permissions", PERMISSIONS);
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    page.permissions(COMMANDS, EXTRA, "soulworlds", format!("{root}/crates"));
    page.section("Settings", SETTINGS);
    page.settings::<Settings>();
    page.check(format!("{root}/docs/reference.md"));
}
