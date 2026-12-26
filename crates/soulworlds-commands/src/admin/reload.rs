//! `/worlds reload`: reads settings, worlds and texts again.

use soulkit::command::{Caller, Outcome};
use soulkit::config::reloaded;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulworlds_core::store::{Change, What};

use super::after_restart;
use crate::{Command, SoulWorlds, WORLDS};

/// How many worlds that have changed are named.
const MOST: usize = 20;

pub const COMMAND: Command =
    Command::new(&["reload"], "soulworlds.core.reload", |_, _| Ok(reload()))
        .within(&WORLDS)
        .text("admin.reload");

/// Reads all of it again and says what has changed.
pub fn reload() -> Outcome<SoulWorlds> {
    Outcome::later(|caller: &dyn Caller<SoulWorlds>| {
        let renewed = caller.own().files.reload();
        let texts = if renewed.settings.iter().all(Problem::is_notice) {
            caller.reload_texts()
        } else {
            Vec::new()
        };
        let mut lines = reloaded(&renewed.settings, &texts);
        lines.extend(renewed.worlds.iter().map(Problem::message));
        lines.extend(renewed.changes.iter().take(MOST).map(told));
        if renewed.changes.len() > MOST {
            let more = renewed.changes.len() - MOST;
            lines.push(Message::new("admin.reload.more").arg(more));
        }
        if !renewed.at_start.is_empty() {
            lines.push(after_restart(&renewed.at_start));
        }
        Ok(lines.into())
    })
}

fn told(change: &Change) -> Message {
    let line = |key| Message::new(key).arg(&*change.name);
    match &change.what {
        What::New => line("admin.reload.new"),
        What::Gone => line("admin.reload.gone"),
        What::Lines(names) => line("admin.reload.changed").arg(names.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::fs;

    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{english, seen};

    #[test]
    fn it_names_what_has_changed_and_what_is_wrong() {
        let (seen, folder) = seen("reload");
        let console = Somebody::console(seen);
        let reload = || type_line(COMMANDS, "/worlds reload", &console, &english()).lines;
        let write = |file: &str, text: &str| fs::write(folder.join(file), text).unwrap();
        let done = "Settings and texts are up to date.";
        assert_eq!(reload(), [done]);

        write("worlds.toml", "[worlds.a]\nenvironment = 'normal'\n[worlds.b]\nenvironment = 'normal'\n");
        assert_eq!(reload(), [done, "a is new.", "b is new."]);
        write("worlds.toml", "[worlds.a]\nenvironment = 'normal'\npvp = false\nhunger = 5\n");
        write("config.toml", "commands.short-names = false\n");
        assert_eq!(
            reload(),
            [
                done,
                "worlds.toml:4: worlds.a.hunger: Must be true or false.",
                "a has changed: pvp.",
                "b is no longer there.",
                "Only after a restart: commands.short-names",
            ]
        );

        write("worlds.toml", "[worlds.a\n");
        write("config.toml", "commands.short-names = 1\n");
        let told = reload();
        assert_eq!(told.len(), 5, "{told:?}");
        assert!(told[0].starts_with("The settings have errors"), "{told:?}");
        assert!(told[2].starts_with("worlds.toml:1: ") && told[3].contains("versions"), "{told:?}");

        let mut many = String::new();
        for number in 0..30 {
            write!(many, "[worlds.w{number}]\nenvironment = 'normal'\n").unwrap();
        }
        write("worlds.toml", &many);
        write("config.toml", "");
        let told = reload();
        assert_eq!(told.len(), 22, "{told:?}");
        assert_eq!(told[21], "And 11 more worlds.");
    }
}
