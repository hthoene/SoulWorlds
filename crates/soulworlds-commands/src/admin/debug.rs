//! `/worlds debug`: what an operator needs to look for a mistake, and how much the console says.

use soulkit::arguments;
use soulkit::command::kind::Whole;
use soulkit::command::{Caller, Optional, Outcome};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulworlds_core::store;
use soulworlds_core::view::Status;

use super::version;
use crate::{Command, SoulWorlds, WORLDS};

/// The setting behind it.
const SETTING: &str = "misc.global-debug";

arguments! {
    struct Input for SoulWorlds {
        level: Option<u32> = Optional(Whole(0, 3)),
    }
}

pub const COMMAND: Command = Command::new(&["debug"], "soulworlds.core.debug", |given, call| {
    let Some(level) = Input::read(given)?.level else {
        return Ok(report(call.caller()).into());
    };
    Ok(Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
        let set = caller.own().files.configure(SETTING, &level.to_string());
        Ok(match set {
            Ok(set) => Message::new("admin.debug.level").arg(set.value).into(),
            Err(problems) => problems.iter().map(Problem::message).collect::<Vec<_>>().into(),
        })
    }))
})
.within(&WORLDS)
.text("admin.debug")
.takes(Input::PARAMS);

fn report(caller: &dyn Caller<SoulWorlds>) -> Vec<Message> {
    let seen = caller.own();
    let worlds = seen.view.worlds();
    let is_loaded = |status: &Status| status.number().is_some();
    let loaded = worlds.iter().filter(|world| is_loaded(&world.status)).count();
    let awake = seen.server.awake();
    let mut lines = vec![
        version::of(&caller.about()),
        Message::new("admin.debug.worlds").arg(worlds.len()).arg(loaded),
        if awake.is_empty() {
            Message::new("admin.debug.asleep")
        } else {
            let awake = awake.into_iter().map(Message::text);
            Message::new("admin.debug.awake").arg(Message::listed(awake))
        },
        Message::new("admin.debug.level").arg(seen.view.settings.misc.global_debug),
    ];
    if seen.view.is_closed {
        lines.push(store::closed().message());
    }
    lines
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_reports_and_sets_how_much_is_said() {
        let town = Town::new("debug", &["arena", "lobby"]);
        town.open("arena", 1);
        let typed = |line: &str| type_line(COMMANDS, line, &Somebody::console(town.seen()), &english()).lines;
        assert_eq!(
            typed("/worlds debug"),
            [
                "Version 1.2.3, native, on Soulshale 0.1.0 for Minecraft 26.4.1",
                "Worlds: 2 known, 1 of them loaded.",
                "Handlers awake: Hunger",
                "What the console is told of changes: 0, from 0 to 3.",
            ]
        );
        assert_eq!(typed("/worlds debug 2"), ["What the console is told of changes: 2, from 0 to 3."]);
        assert_eq!(town.seen().view.settings.misc.global_debug, 2);
        assert_eq!(typed("/worlds debug 4")[0], "The number must be from 0 to 3.");
        town.close();
        assert!(typed("/worlds debug")[4].starts_with("worlds.toml: "));
    }
}
