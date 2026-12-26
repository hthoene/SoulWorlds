//! `/worlds migrate multiverse`: takes over worlds, settings and players of Multiverse.

use soulkit::arguments;
use soulkit::command::kind::Word;
use soulkit::command::{Caller, LongSwitch, Optional, Outcome};

use crate::seen::asker;
use crate::{Command, Moving, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        folder: Option<String> = Optional(Word),
        only_shows: bool = LongSwitch("dry-run", None),
    }
}

pub const COMMAND: Command = Command::new(
    &["migrate multiverse"],
    "soulworlds.core.migrate",
    |given, call| {
        let Input { folder, only_shows } = Input::read(given)?;
        let asker = asker(call.caller());
        let what = Moving::Multiverse { folder, only_shows };
        Ok(Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
            Ok(caller.own().server.take_over(what, asker)?.into())
        }))
    },
)
.within(&WORLDS)
.text("moving.migrate")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn both_take_what_was_typed() {
        let town = Town::new("migrate", &["arena"]);
        let console = Somebody::console(town.seen());
        let typed = |line: &str| {
            type_line(COMMANDS, line, &console, &english());
            town.asked()
        };
        assert_eq!(
            typed("/worlds migrate multiverse old/plugins --dry-run"),
            ["Multiverse { folder: Some(\"old/plugins\"), only_shows: true }"]
        );
        assert_eq!(
            typed("/worlds migrate multiverse"),
            ["Multiverse { folder: None, only_shows: false }"]
        );
        let told = typed("/worlds inventories playerdata import arena old --replace");
        assert!(told[0].starts_with("PlayerData") && told[0].contains("replaces: true"), "{told:?}");
        assert_eq!(typed("/worlds inventories playerdata import gone"), [""; 0]);
    }
}
