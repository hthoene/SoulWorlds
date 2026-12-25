//! SoulWorlds' commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`. The areas are the sections of the specification.

#![forbid(unsafe_code)]

mod admin;
#[cfg(test)]
mod reference;

use soulkit::command::{self, App};

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulWorlds;

impl App for SoulWorlds {
    type Own = ();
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
const WORLDS: Group = Group::new(&["worlds", "soulworlds"]).familiar(&["wo"]);

/// The commands of each area, which has a folder here and in `lang/`.
pub const COMMANDS: command::Commands<SoulWorlds> = &[admin::COMMANDS];

#[cfg(test)]
mod tests {
    use soulkit::testing::{English, Somebody, check_commands, check_random_lines};

    use super::*;

    pub fn english() -> English {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang");
        English::read("soulworlds", folder)
    }

    #[test]
    fn descriptions_and_texts_are_complete() {
        // The core and the plugin have texts as well.
        let source = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        check_commands(COMMANDS, &Somebody::player(()), &english(), source);
    }

    #[test]
    fn no_command_fails_on_random_lines() {
        let words = ["worlds", "wo", "soulworlds", "version", "world", "2"];
        check_random_lines(COMMANDS, &Somebody::player(()), &words);
    }
}
