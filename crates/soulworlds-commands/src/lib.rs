//! SoulWorlds' commands. They answer with what should happen instead of calling the server, so
//! everything here is tested without one.
//!
//! A new command is one file in the folder of its area plus its name in the `area!` list there;
//! its texts go into `lang/<area>/`. The areas are the sections of the specification.

#![forbid(unsafe_code)]

mod admin;
#[cfg(test)]
mod reference;

use std::fmt;
use std::sync::Arc;

use soulkit::command::{self, App};
use soulworlds_core::store::Files;
use soulworlds_core::view::View;

/// The plugin, as its commands and their argument types see it.
#[derive(Clone, Copy, Debug)]
pub struct SoulWorlds;

impl App for SoulWorlds {
    type Own = Seen;
    type Effect = Effect;
}

/// What commands may use.
#[derive(Clone)]
pub struct Seen {
    /// The worlds and settings, the same for all of one typed line.
    pub view: Arc<View>,
    /// The files behind them.
    pub files: Arc<dyn Files>,
}

impl fmt::Debug for Seen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seen")
            .field("view", &self.view)
            .finish_non_exhaustive()
    }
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
    use std::path::PathBuf;

    use soulkit::testing::{English, Somebody, check_commands, check_random_lines, folder};
    use soulworlds_core::store::Known;

    use super::*;

    /// What commands see of a new folder, which is there as well.
    pub fn seen(name: &str) -> (Seen, PathBuf) {
        let folder = folder(name);
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems, []);
        let seen = Seen {
            view: known.view(),
            files: Arc::new(known),
        };
        (seen, folder)
    }

    pub fn english() -> English {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang");
        English::read("soulworlds", folder)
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
        ];
        check_random_lines(COMMANDS, &Somebody::player(seen("random").0), &words);
    }
}
