//! SoulWorlds' commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`. The areas are the sections of the specification.

#![forbid(unsafe_code)]

mod admin;
mod being;
mod kind;
mod list;
mod look;
mod modify;
mod pages;
#[cfg(test)]
mod reference;
mod rule;
mod seen;
#[cfg(test)]
mod testing;
mod travel;
mod world;

use soulkit::command::{self, App};

pub use admin::question;
pub use seen::{AtBorder, Person, Seen, Server, Travel, Trip};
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
    travel::COMMANDS,
    list::COMMANDS,
    modify::COMMANDS,
    being::COMMANDS,
    rule::COMMANDS,
    admin::COMMANDS,
];

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, check_commands, check_random_lines};

    use super::*;
    use crate::testing::{Town, english, seen};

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
        ];
        let town = Town::new("random", &["arena", "overworld"]);
        check_random_lines(COMMANDS, &Somebody::player(town.seen()), &words);
    }
}
