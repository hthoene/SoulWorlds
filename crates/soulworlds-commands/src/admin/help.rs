//! `/worlds help`: all commands, or everything about one.

use soulkit::arguments;
use soulkit::command::help::{self, OneTopic, Topic};
use soulkit::command::kind::{PAGE, Rest};
use soulkit::command::{Caller, Fault, Kind, LongSetting, Offers, Optional};
use soulkit::message::Message;

use crate::{COMMANDS, Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        command: Option<Topic<SoulWorlds>> = Optional(OneCommand),
        number: Option<usize> = Optional(PAGE),
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
    }
}

pub const COMMAND: Command = Command::new(&["help"], "soulworlds.help", |given, call| {
    let input = Input::read(given)?;
    let page = input.page.or(input.number);
    let again = call.command().typed();
    Ok(help::show(COMMANDS, input.command.as_ref(), page, &again, call.caller())?.into())
})
.within(&WORLDS)
.text("admin.help")
.takes(Input::PARAMS);

/// A command by its name, with or without the first word: `list`, `/worlds list`.
#[derive(Debug)]
struct OneCommand;

const TOPIC: OneTopic<SoulWorlds> = OneTopic(|| COMMANDS);

impl Kind<SoulWorlds> for OneCommand {
    type Value = Topic<SoulWorlds>;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Self::Value, Fault> {
        let short = TOPIC.parse(&format!("{} {text}", WORLDS.typed()), caller);
        short.or_else(|_| TOPIC.parse(text, caller))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let commands = COMMANDS.concat().into_iter();
        for command in commands.filter(|one| one.is_shown(|node| caller.may(node))) {
            command.names.iter().for_each(|name| offers.add(name));
        }
    }

    fn explain(&self) -> Message {
        Message::new("common.kind.topic")
    }

    fn rest(&self) -> Rest {
        Rest::ButFlags
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};

    use crate::COMMANDS;
    use crate::testing::{english, seen};

    #[test]
    fn it_lists_commands_and_explains_one() {
        let anna = Somebody::player(seen("help").0);
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let all = typed("/worlds");
        assert!(all[0].starts_with("Commands · page 1 of "), "{all:?}");
        assert_eq!(typed("/wo help"), all);
        assert_eq!(typed("/worlds help 2"), typed("/worlds help --page 2"));
        let list = typed("/worlds help list");
        assert_eq!(list[0], "/worlds list [--raw] [--page <page>] [--filter <filter>]");
        assert_eq!(typed("/worlds help /worlds list"), list);
        assert_eq!(typed("/worlds help moon")[0], "Unknown command.");
        assert_eq!(complete_line(COMMANDS, "/worlds help who", &anna), ["/worlds help who", "/worlds help whoall"]);
    }
}
