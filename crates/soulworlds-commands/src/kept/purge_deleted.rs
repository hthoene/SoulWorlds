//! `/worlds purge-deleted`: deletes kept worlds for good.

use soulkit::arguments;
use soulkit::command::Required;
use soulkit::message::Message;
use soulworlds_core::work::{Purge, size};

use super::kinds::KeptWorlds;
use crate::seen::asker;
use crate::{Command, SoulWorlds, WORLDS, question};

/// How many of them a question names.
const NAMED: usize = 10;

arguments! {
    struct Input for SoulWorlds {
        world: Vec<u64> = Required(KeptWorlds { or_all: true }),
    }
}

pub const COMMAND: Command = Command::new(&["purge-deleted"], "soulworlds.core.purgedeleted", |given, call| {
    let numbers = Input::read(given)?.world;
    let view = &call.own().view;
    let these = || numbers.iter().filter_map(|&number| view.kept.find(number));
    let named = these().take(NAMED).map(|kept| {
        let shown = Message::new("kept.purge-deleted.one");
        shown.arg(kept.shown()).arg(size(kept.bytes))
    });
    let mut names = Message::listed(named);
    if numbers.len() > NAMED {
        names = Message::new("kept.purge-deleted.more")
            .arg(names)
            .arg(numbers.len() - NAMED);
    }
    let why = Message::new("kept.purge-deleted.sure").arg(names);
    call.confirm(question(&view.settings, why, &numbers))?;
    for purge in these().filter_map(|kept| Purge::new(kept)) {
        call.own().work(Box::new(purge), asker(call.caller()))?;
    }
    let begun = Message::new("kept.purge-deleted.begun").arg(numbers.len());
    Ok(begun.into())
})
.within(&WORLDS)
.text("kept.purge-deleted")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use super::*;
    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_asks_before_one_all_of_a_name_or_all_go() {
        let town = Town::new("purge-deleted", &["arena"]);
        town.keep(1, "arena", 3);
        town.keep(2, "lobby", 2);
        town.keep(3, "arena", 1);
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let purge = |number| Purge::new(town.seen().view.kept.find(number).unwrap()).unwrap();
        for (line, numbers) in [("#2", &[2][..]), ("Arena", &[1, 3]), ("*", &[1, 2, 3])] {
            let asked = typed(&format!("/worlds purge-deleted {line}"));
            assert!(asked[0].starts_with("Delete for good: "), "{asked:?}");
            assert_eq!(town.asked(), Vec::<String>::new());
            typed("/worlds confirm 123");
            let expected: Vec<_> = numbers.iter().map(|&number| format!("{:?}", purge(number))).collect();
            assert_eq!(town.asked(), expected);
        }
        assert!(typed("/worlds purge-deleted overworld")[0].starts_with("No kept world"));
    }
}
