//! SoulWorlds' commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`. The areas are the sections of the specification.

#![forbid(unsafe_code)]

mod admin;
mod being;
pub mod foreign;
mod inventory;
mod kept;
mod kind;
mod link;
mod list;
mod look;
mod modify;
mod moving;
mod pages;
mod portal;
#[cfg(test)]
mod reference;
mod rule;
mod seen;
#[cfg(any(test, feature = "testing"))]
#[allow(clippy::unwrap_used, reason = "a failure ends the test")]
pub mod testing;
mod travel;
mod world;

use std::sync::{PoisonError, RwLock};

use soulkit::command::{self, App};
use soulworlds_core::settings::Parts;

pub use admin::question;
pub use look::is_shown_to;
pub use portal::does as portal_does;
pub use seen::{
    Answers, Asker, AtBorder, BeforeAndAfter, Counted, Edit, Gift, Inventories, Moving, Person,
    Portals, Registered, Seen, Server, Show, ShowUsage, Travel, Trip, Usage, Use, Weighed,
};
pub use travel::{NODES, coordinates};

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulWorlds;

impl App for SoulWorlds {
    type Own = Seen;
    type Effect = Effect;
}

/// What a command can want besides an answer. The plugin does it.
#[derive(Debug)]
pub enum Effect {}

/// A command of SoulWorlds.
pub type Command = command::Command<SoulWorlds>;

/// Commands that share a first word.
pub type Group = command::Group<SoulWorlds>;

/// The first word of all commands: our own names, then the short one, which a setting takes away.
const WORLDS: Group = Group::new(&["worlds", "soulworlds"])
    .familiar(&["wo"])
    .alone("help");

/// The commands of each area, which has a folder here and in `lang/`.
pub const COMMANDS: command::Commands<SoulWorlds> = &[
    world::COMMANDS,
    kept::COMMANDS,
    travel::COMMANDS,
    list::COMMANDS,
    modify::COMMANDS,
    link::COMMANDS,
    portal::COMMANDS,
    inventory::COMMANDS,
    being::COMMANDS,
    rule::COMMANDS,
    moving::COMMANDS,
    admin::COMMANDS,
];

/// An area an operator can switch off, and whether it is on.
type Part = (&'static [&'static Command], fn(&Parts) -> bool);

const PARTS: &[Part] = &[
    (link::COMMANDS, |on| on.netherportals),
    (portal::COMMANDS, |on| on.portals),
    (inventory::COMMANDS, |on| on.inventories),
];

/// Those that are not switched off.
static IN_USE: RwLock<command::Commands<SoulWorlds>> = RwLock::new(COMMANDS);

/// The commands without those of parts that are off. Only when the plugin starts.
pub fn commands(on: &Parts) -> command::Commands<SoulWorlds> {
    let first = |area: &[&Command]| area.first().map(|command| command.names);
    let off = PARTS.iter().filter(|(_, is_on)| !is_on(on));
    let off: Vec<_> = off.map(|(area, _)| first(area)).collect();
    let mut all = COMMANDS;
    if !off.is_empty() {
        let areas = COMMANDS.iter().copied();
        let areas: Vec<_> = areas.filter(|area| !off.contains(&first(area))).collect();
        // They live as long as the plugin.
        all = areas.leak();
    }
    *IN_USE.write().unwrap_or_else(PoisonError::into_inner) = all;
    all
}

/// What help tells of.
fn in_use() -> command::Commands<SoulWorlds> {
    *IN_USE.read().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, check_commands, check_languages, check_random_lines};

    use super::*;
    use crate::testing::{Town, english, seen};

    #[test]
    fn languages_fit() {
        check_languages(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"));
    }

    #[test]
    fn descriptions_and_texts_are_complete() {
        // The core and the plugin have texts as well.
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        check_commands(
            COMMANDS,
            &Somebody::player(seen("texts").0),
            &english(),
            source,
        );
    }

    #[test]
    fn a_part_that_is_off_has_no_commands() {
        let all = COMMANDS.concat().len();
        let mut on = Parts::default();
        assert_eq!(commands(&on).concat().len(), all);
        on.netherportals = false;
        on.portals = false;
        on.inventories = false;
        let without = commands(&on).concat();
        let off = [link::COMMANDS, portal::COMMANDS, inventory::COMMANDS];
        let off: usize = off.iter().map(|area| area.len()).sum();
        assert_eq!(without.len(), all - off);
        assert_eq!(in_use().concat().len(), without.len());
        commands(&Parts::default());
    }

    #[test]
    fn no_command_fails_on_random_lines() {
        let words = [
            "worlds",
            "wo",
            "soulworlds",
            "version",
            "world",
            "2",
            "reload",
            "config",
            "commands.short-names",
            "true",
            "\"",
            "-x",
            "list",
            "--raw",
            "--page",
            "--filter",
            "info",
            "arena",
            "modify",
            "set",
            "add",
            "world-blacklist",
            "pvp",
            "who",
            "whoall",
            "generators",
            "help",
            "debug",
            "confirm",
            "create",
            "import",
            "load",
            "unload",
            "remove",
            "normal",
            "--seed",
            "--properties",
            "pvp=no,",
            "-f",
            "1,2,3",
            "-r",
            "tp",
            "spawn",
            "setspawn",
            "check",
            "anchor",
            "delete",
            "@a",
            "Ben,@s",
            "a:hub",
            "e:arena:~,1,2",
            "ca:",
            "--unsafe",
            "entity-spawn-config",
            "monster",
            "exceptions",
            "purge-all-entities",
            "animal,misc",
            "gamerule",
            "keepInventory",
            "worldborder",
            "center",
            "-5.5",
            "2d",
            "meta",
            "np",
            "link",
            "unlink",
            "nether",
            "-b",
            "clone",
            "regen",
            "deleted",
            "restore",
            "purge-deleted",
            "#3",
            "*",
            "as",
            "exchange",
            "--now",
            "p",
            "exit",
            "p:exit",
            "location",
            "@selected-region",
            "action",
            "portal-usage.portal-cooldown",
            "migrate",
            "multiverse",
            "--dry-run",
            "playerdata",
            "--replace",
            "inventories",
            "inv",
            "create-group",
            "add-worlds",
            "remove-shares",
            "add-disabled-shares",
            "r=a|b,c",
            "all,-xp",
            "default",
            "check-group-conflicts",
            "toggle",
            "last_location",
            "view",
            "give",
            "creative",
            "stone",
            "-e",
            "bulkedit",
            "playerprofile",
            "clear",
            "clone-world-group",
            "clone-player",
            "@all",
            "world=arena;group=default",
            "group=",
            "undo",
        ];
        let town = Town::new("random", &["arena", "overworld"]);
        town.keep(3, "arena", 1);
        check_random_lines(COMMANDS, &Somebody::player(town.seen()), &words);
    }
}
