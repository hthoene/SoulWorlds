//! `/worlds restore`: brings a kept world back.

use soulkit::arguments;
use soulkit::command::kind::Choice;
use soulkit::command::{LongSwitch, Optional, Required};
use soulkit::message::Message;
use soulworlds_core::kept::Kept;
use soulworlds_core::name::Key;
use soulworlds_core::work::{Restore, Unload};

use super::kinds::KeptWorlds;
use super::{Sure, deleted, restoring};
use crate::world::{begin, new::NewName, people};
use crate::{Command, SoulWorlds, WORLDS};

/// What to do if its name is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    As,
    Exchange,
}

const HOW: Choice<How> = Choice(&[(&["as"], How::As), (&["exchange"], How::Exchange)]);

arguments! {
    struct Input for SoulWorlds {
        world: Vec<u64> = Required(KeptWorlds { or_all: false }),
        how: Option<How> = Optional(HOW),
        name: Option<(Box<str>, Key)> = Optional(NewName),
        remove_players: bool = LongSwitch("remove-players", Some('r')),
    }
}

pub const COMMAND: Command = Command::new(&["restore"], "soulworlds.core.restore", |given, call| {
    let given = Input::read(given)?;
    let (view, server) = (&call.own().view, &call.own().server);
    let [number] = given.world[..] else {
        let several = Message::new("kept.restore.several");
        let newest_first = view.kept.all().iter().rev();
        let these = newest_first.filter(|kept| given.world.contains(&kept.number));
        let these = these.map(|kept| deleted::line(view, kept, server.now()));
        return Ok(std::iter::once(several).chain(these).collect::<Vec<_>>().into());
    };
    let gone = || Message::new("kept.no-such").arg(format!("#{number}"));
    let kept: &Kept = view.kept.find(number).ok_or_else(gone)?;
    let restore = Restore::new(kept).ok_or_else(gone)?;
    let (name, key) = (&kept.entry.name, &kept.entry.key);
    match (given.how, given.name) {
        (Some(How::As), Some((name, key))) => {
            begin(call, restore.called(&name, key), "kept.restore.begun", &name)
        }
        (None, None) if view.get(key).is_none() => {
            begin(call, restore, "kept.restore.begun", name)
        }
        (None, None) => {
            let command = restoring(kept);
            let taken = Message::new("kept.restore.taken").arg(&**name);
            let other = Message::typed(format!("{command} as <new name>"));
            let exchange = Message::typed(format!("{command} exchange"));
            Err(taken.arg(other).arg(exchange).into())
        }
        (Some(How::Exchange), None) => {
            let there = view.get(key).cloned();
            let none = || Message::new("kept.restore.nothing-there").arg(&**name);
            let world = there.ok_or_else(none)?;
            let present = &world.entry;
            let present = Unload::new(key.clone(), &present.name, people(given.remove_players));
            let sure = Sure {
                operation: restore.instead_of(present),
                why: Message::new("kept.restore.sure").arg(&**name).arg(kept.shown()),
                begun: Message::new("kept.restore.begun").arg(&**name),
                sends_away: given.remove_players,
                world,
            };
            sure.ask(call, number)
        }
        _ => Err(Message::new("kept.restore.how").into()),
    }
})
.within(&WORLDS)
.text("kept.restore")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};
    use soulworlds_core::work::People;

    use super::*;
    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_leaves_the_choice_if_a_name_means_several_or_is_taken() {
        let town = Town::new("restore", &["Arena"]);
        town.keep(1, "arena", 3);
        town.keep(2, "lobby", 2);
        town.keep(3, "lobby", 1);
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| {
            let line = format!("/worlds restore {line}");
            type_line(COMMANDS, &line, &anna, &english()).lines
        };
        let restore = |number| Restore::new(town.seen().view.kept.find(number).unwrap()).unwrap();
        let told = typed("lobby");
        assert_eq!((told.len(), &*told[0]), (3, "Several kept worlds had this name. Choose one:"));
        assert!(told[1].starts_with("#3 lobby"));
        assert_eq!(typed("#2"), ["lobby is coming back."]);
        assert_eq!(town.asked(), [format!("{:?}", restore(2))]);

        let taken = "There is a world arena now. Type /worlds restore #1 as <new name> for another \
            name, or /worlds restore #1 exchange to keep the present one instead.";
        assert_eq!(typed("arena"), [taken]);
        assert_eq!(typed("arena as Old"), ["Old is coming back."]);
        let old = restore(1).called("Old", Key::parse("old").unwrap());
        assert_eq!(town.asked(), [format!("{old:?}")]);

        let asked = typed("#1 exchange");
        assert!(asked[0].starts_with("Put arena (#1) in the place of arena, which is kept instead?"), "{asked:?}");
        assert_eq!(town.asked(), Vec::<String>::new());
        let confirmed = type_line(COMMANDS, "/worlds confirm 123", &anna, &english()).lines;
        assert_eq!(confirmed, ["arena is coming back."]);
        let present = Unload::new(Key::parse("arena").unwrap(), "Arena", People::Stay);
        assert_eq!(town.asked(), [format!("{:?}", restore(1).instead_of(present))]);

        assert_eq!(typed("#2 exchange"), ["There is no world lobby now, so it can just come back."]);
        for line in ["#1 as", "#1 exchange old"] {
            assert_eq!(typed(line), ["Type as <new name>, exchange, or nothing behind the world."]);
        }
        assert_eq!(typed("#9")[..1], ["No kept world is called #9. /worlds deleted lists them."]);
        let offered = complete_line(COMMANDS, "/worlds restore ", &anna);
        let offered: Vec<_> = offered.iter().filter_map(|line| line.rsplit(' ').next()).collect();
        assert_eq!(offered[..5], ["#3", "#2", "#1", "lobby", "arena"]);
    }
}
