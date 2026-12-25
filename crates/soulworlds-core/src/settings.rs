//! The settings of `config.toml`. A new one is an entry here; the file, its comments, its checks and
//! the defaults come from that.

use soulkit::config::{Choice, Colors, List, Rule, Section, Switch, Text, Value, Whole};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::{message_settings, settings};

/// The name of the file.
pub const FILE: &str = "config.toml";

/// The settings that count from the next start on, alone or with their whole table.
const AT_START: &[(&str, Option<&str>)] = &[("commands", None), ("world", Some("wait-for-worlds"))];

settings! {
    /// SoulWorlds' settings. A wrong value is reported with its line, and its default stays in force.
    pub struct Settings {
        commands: Commands,
        command: Typing,
        world: Worlds,
        messages: Messages,
        colors: Colors,
        misc: Misc,
    }
}

settings! {
    /// The names of the commands.
    pub struct Commands {
        /// Whether /worlds also answers to /wo. A name another plugin has already taken stays with it.
        /// Takes effect after a restart.
        short_names: bool = true => Switch,
        /// Further names for /worlds, for players who are used to something else, such as ["welten"].
        /// Takes effect after a restart.
        extra_names: Vec<String> = Vec::new() => List(CommandName, 20),
    }
}

settings! {
    /// How commands understand what is typed.
    pub struct Typing {
        /// Whether a world can be named by its alias as well.
        resolve_alias_name: bool = true => Switch,
        /// Who is asked before something that cannot be taken back: "enable" for everybody,
        /// "player_only", "disable_command_blocks" and "disable_console" for all but those, or
        /// "disable" for nobody.
        confirm_mode: ConfirmMode = ConfirmMode::Everybody => CONFIRM_MODES,
        /// Whether the answer needs the number of three digits that the question shows.
        use_confirm_otp: bool = true => Switch,
        /// How many seconds a question waits for its answer.
        confirm_timeout: u32 = 30 => Whole(1, 3600),
    }
}

/// Who is asked before something that cannot be taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmMode {
    /// Everybody.
    Everybody,
    /// Only players.
    Players,
    /// Everybody but command blocks.
    NotBlocks,
    /// Everybody but the console.
    NotConsole,
    /// Nobody.
    Nobody,
}

const CONFIRM_MODES: Choice<ConfirmMode> = Choice(&[
    ("enable", ConfirmMode::Everybody),
    ("player_only", ConfirmMode::Players),
    ("disable_command_blocks", ConfirmMode::NotBlocks),
    ("disable_console", ConfirmMode::NotConsole),
    ("disable", ConfirmMode::Nobody),
]);

settings! {
    /// What fits nowhere else.
    pub struct Misc {
        /// What the console is told, to look for a mistake. 0: nothing. 1: which worlds change.
        /// 2: also which handlers are awake then. 3: also when worlds.toml is written.
        global_debug: u32 = 0 => Whole(0, 3),
    }
}

settings! {
    /// How worlds become known and are worked on.
    pub struct Worlds {
        /// Whether the main world, its Nether and its End are known from the start.
        auto_import_default_worlds: bool = true => Switch,
        /// Whether worlds other plugins or the server's own settings load become known by themselves.
        auto_import_3rd_party_worlds: bool = true => Switch,
        /// Worlds of other plugins that never become known by themselves, by name or key. * stands for
        /// anything, such as ["plot_*"].
        auto_import_ignore: Vec<String> = Vec::new() => List(Text, 1000),
        /// How many worlds are made beside each other. Further ones wait.
        create_limit_at_once: u32 = 1 => Whole(1, 16),
        /// Whether nobody can join until all worlds are loaded that are loaded at the start. Without it
        /// the server opens as soon as the main world is there, and the others follow.
        wait_for_worlds: bool = false => Switch,
    }
}

message_settings! {
    pub struct Messages for "SoulWorlds" {}
}

/// The first word of a command, without the slash.
#[derive(Clone, Copy, Debug)]
struct CommandName;

impl Rule for CommandName {
    type Value = String;

    fn read(&self, value: &Value<'_>) -> Result<String, Message> {
        let is_known = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-');
        let name = value.as_str().filter(|name| {
            let length = name.len();
            (1..=32).contains(&length) && name.bytes().all(is_known)
        });
        let name = name.map(str::to_owned);
        name.ok_or_else(|| Message::new("settings.not-a-command"))
    }

    fn write(&self, value: &String) -> String {
        format!("\"{value}\"")
    }
}

/// A setting as it stands in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    /// Its whole key, such as `messages.prefix`.
    pub key: String,
    /// Its value with the signs of the file.
    pub value: String,
    /// What it does, on one line.
    pub about: String,
}

/// Every setting, in the order of the file.
pub fn all(settings: &Settings) -> Vec<Setting> {
    let parts = settings.parts("").into_iter();
    let entries = parts.flat_map(|part| {
        let path = part.path;
        let entries = part.entries.into_iter();
        entries.map(move |entry| Setting {
            key: format!("{path}.{}", entry.name),
            value: entry.value,
            about: one_line(entry.about),
        })
    });
    entries.collect()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The settings with another value for one of them, typed with or without the quotes and brackets
/// of the file.
pub(crate) fn with(settings: &Settings, key: &str, typed: &str) -> Result<Settings, Vec<Problem>> {
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let list: Vec<_> = typed.split(',').map(|one| quoted(one.trim())).collect();
    let ways = [
        typed.to_owned(),
        quoted(typed),
        format!("[{}]", list.join(", ")),
    ];
    let mut wrong = Vec::new();
    for value in ways {
        let line = format!("{key} = {value}");
        let (read, mut problems) = Settings::read_over(settings, FILE, &line);
        if problems.is_empty() {
            return Ok(read);
        }
        // What is no TOML at all has no key; what the rule says about a value is worth more.
        problems.retain(|problem| !problem.key.is_empty());
        if wrong.is_empty() {
            wrong = problems;
        }
    }
    for problem in &mut wrong {
        problem.line = None;
    }
    Err(wrong)
}

/// The settings that differ and count only from the next start on.
pub(crate) fn waiting(at_start: &Settings, now: &Settings) -> Vec<String> {
    let both = all(at_start).into_iter().zip(all(now));
    let differ = both.filter(|(before, now)| before != now);
    let keys = differ.map(|(_, now)| now.key);
    keys.filter(|key| {
        key.split_once('.').is_some_and(|(table, name)| {
            let is_meant = |(its, only): &(&str, Option<&str>)| {
                *its == table && only.is_none_or(|only| only == name)
            };
            AT_START.iter().any(is_meant)
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }

    #[test]
    fn a_setting_is_typed_with_or_without_the_signs_of_the_file() {
        let default = Settings::default();
        let with = |key, typed| with(&default, key, typed);
        let read = with("command.resolve-alias-name", "false").unwrap();
        assert!(!read.command.resolve_alias_name);
        for typed in ["Welt \"1\"", "\"Welt \\\"1\\\"\""] {
            assert_eq!(
                with("messages.prefix", typed).unwrap().messages.prefix,
                "Welt \"1\""
            );
        }
        for typed in ["welten,mondes", "[\"welten\", \"mondes\"]"] {
            let read = with("commands.extra-names", typed).unwrap();
            assert_eq!(read.commands.extra_names, ["welten", "mondes"]);
            assert_eq!(waiting(&default, &read), ["commands.extra-names"]);
        }
        let wrong = with("commands.extra-names", "Zwei Worte").unwrap_err();
        assert_eq!((wrong.len(), wrong[0].line), (1, None));
        assert!(with("command.resolve-alias-name", "maybe").is_err());
        assert!(with("no.such", "1").is_err());
        assert_eq!(waiting(&default, &default), Vec::<String>::new());
    }
}
