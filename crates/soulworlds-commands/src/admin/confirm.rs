//! `/worlds confirm`: agrees to what a command has asked. [`question`] is how commands ask.

use std::hash::Hash;

use soulkit::command::confirm::{Question, Whom};
use soulkit::message::Message;
use soulworlds_core::settings::{ConfirmMode, Settings};

use crate::{Command, WORLDS};

pub const COMMAND: Command = Command::confirm_number(&["confirm"], "soulworlds.core.confirm")
    .within(&WORLDS)
    .text("admin.confirm");

/// A question before something that cannot be taken back, asked the way the settings say. `stamp`
/// is all the answer depends on.
pub fn question(settings: &Settings, why: Message, stamp: impl Hash) -> Question {
    let typing = &settings.command;
    let whom = match typing.confirm_mode {
        ConfirmMode::Everybody => Whom::Everybody,
        ConfirmMode::Players => Whom::Players,
        ConfirmMode::NotBlocks => Whom::NotBlocks,
        ConfirmMode::NotConsole => Whom::NotConsole,
        ConfirmMode::Nobody => Whom::Nobody,
    };
    Question::new(why, stamp)
        .numbered(typing.use_confirm_otp)
        .seconds(typing.confirm_timeout)
        .only(whom)
}

#[cfg(test)]
mod tests {
    use soulkit::command::Commands;
    use soulkit::testing::{Somebody, type_line};

    use super::*;
    use crate::SoulWorlds;
    use crate::testing::{Town, english};

    const DROP: Command = Command::new(&["drop"], "soulworlds.core.drop", |_, call| {
        let view = &call.own().view;
        let why = Message::text("Drop all?");
        call.confirm(question(&view.settings, why, view.worlds().len()))?;
        Ok(Message::text("Gone.").into())
    })
    .within(&WORLDS);
    const COMMANDS: Commands<SoulWorlds> = &[&[&DROP, &COMMAND]];

    #[test]
    fn it_asks_as_the_settings_say() {
        let town = Town::new("confirm", &["arena"]);
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let (anna, console) = (Somebody::player(town.seen()), Somebody::console(town.seen()));
        let asked = ["Drop all?", "Type /worlds confirm 123 within 30 seconds to agree."];
        assert_eq!(typed("/worlds drop", &anna), asked);
        assert_ne!(typed("/worlds confirm", &anna), ["Gone."]);
        assert_eq!(typed("/worlds confirm 123", &anna), ["Gone."]);
        assert_eq!(typed("/worlds drop", &console), asked);

        let files = town.seen().files;
        files.configure("command.confirm-mode", "player_only").unwrap();
        files.configure("command.use-confirm-otp", "false").unwrap();
        files.configure("command.confirm-timeout", "5").unwrap();
        let (anna, console) = (Somebody::player(town.seen()), Somebody::console(town.seen()));
        assert_eq!(typed("/worlds drop", &console), ["Gone."]);
        assert_eq!(typed("/worlds drop", &anna)[1], "Type /worlds confirm within 5 seconds to agree.");
        assert_eq!(typed("/worlds confirm", &anna), ["Gone."]);
    }
}
