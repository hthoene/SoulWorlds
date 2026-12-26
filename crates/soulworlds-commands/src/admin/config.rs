//! `/worlds config`: shows and sets the settings of the whole server.

use soulkit::arguments;
use soulkit::command::kind::Words;
use soulkit::command::{Caller, Fault, Kind, Offers, Optional, Outcome, Required};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulworlds_core::settings::{self, Setting};

use super::after_restart;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        setting: Setting = Required(SettingOf("")),
        value: Option<String> = Optional(Words),
    }
}

pub const COMMAND: Command = Command::new(&["config"], "soulworlds.core.config", |given, _| {
    let Input { setting, value } = Input::read(given)?;
    Ok(configure(setting, value))
})
.within(&WORLDS)
.text("admin.config")
.takes(Input::PARAMS);

/// Shows a setting, or sets it.
pub fn configure(setting: Setting, value: Option<String>) -> Outcome<SoulWorlds> {
    let Some(value) = value else {
        let is = Message::new("admin.config.is")
            .arg(setting.key)
            .arg(setting.value);
        return vec![is, Message::text(setting.about)].into();
    };
    Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
        let set = match caller.own().files.configure(&setting.key, &value) {
            Ok(set) => set,
            Err(problems) => {
                let lines: Vec<_> = problems.iter().map(Problem::message).collect();
                return Ok(lines.into());
            }
        };
        let mut lines = vec![
            Message::new("admin.config.set")
                .arg(&*setting.key)
                .arg(set.value),
        ];
        if set.is_at_start {
            lines.push(after_restart(&[setting.key]));
        }
        Ok(lines.into())
    })
}

/// A setting by its key, which need not begin with this.
#[derive(Debug)]
pub struct SettingOf(pub &'static str);

impl Kind<SoulWorlds> for SettingOf {
    type Value = Setting;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Setting, Fault> {
        let mut all = settings::all(&caller.own().files.stored()).into_iter();
        let is_meant = |setting: &Setting| {
            let short = setting.key.strip_prefix(self.0);
            short.is_some_and(|short| short.eq_ignore_ascii_case(text))
                || (short.is_some() && setting.key.eq_ignore_ascii_case(text))
        };
        let found = all.find(is_meant);
        found.ok_or_else(|| Fault::new(0..text.len(), Message::new("common.config.unknown-key")))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        for setting in settings::all(&caller.own().view.settings) {
            if let Some(short) = setting.key.strip_prefix(self.0) {
                offers.add(short);
            }
        }
    }

    fn explain(&self) -> Message {
        Message::new("admin.config.settings")
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing::{Somebody, complete_line, type_line};

    use crate::COMMANDS;
    use crate::testing::{english, seen};

    #[test]
    fn it_shows_sets_and_explains() {
        let (seen, folder) = seen("config");
        let console = Somebody::console(seen);
        let typed = |line: &str| type_line(COMMANDS, line, &console, &english()).lines;
        let told = typed("/worlds config messages.prefix");
        assert_eq!(told[0], "messages.prefix is \"SoulWorlds\".");
        assert!(told[1].starts_with("The name in front"), "{told:?}");

        let told = typed("/worlds config messages.prefix My Worlds");
        assert_eq!(told, ["messages.prefix is now \"My Worlds\"."]);
        let told = typed("/worlds config commands.extra-names welten,monde");
        assert_eq!(
            told,
            [
                "commands.extra-names is now [\"welten\", \"monde\"].",
                "Only after a restart: commands.extra-names",
            ]
        );
        let text = fs::read_to_string(folder.join("config.toml")).unwrap();
        assert!(text.contains("prefix = \"My Worlds\""), "{text}");

        let told = typed("/worlds config commands.short-names perhaps");
        assert_eq!(told, ["config.toml: commands.short-names: Must be true or false."]);
        assert_eq!(typed("/worlds config moon")[0], "There is no such setting.");
        let offered = complete_line(COMMANDS, "/worlds config commands.", &console);
        let line = |key: &str| format!("/worlds config commands.{key}");
        assert_eq!(offered, ["short-names", "extra-names"].map(line));
    }
}
