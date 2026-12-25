//! `/worlds who`: the players in a world.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::message::Message;
use soulworlds_core::name::Key;

use super::named;
use crate::kind::{AnyWorld, key_of};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(AnyWorld),
    }
}

pub const COMMAND: Command = Command::new(&["who"], "soulworlds.core.list.who", |given, call| {
    let key = key_of(call, Input::read(given)?.world)?;
    let seen = call.own();
    let people = seen.server.people(call.sender()).into_iter();
    let here = people.filter(|person| person.world == key);
    let mut names: Vec<_> = here.map(|person| person.name).collect();
    names.sort_unstable();
    let world = look::name(&seen.view, &key);
    Ok(if names.is_empty() {
        Message::new("list.who.nobody").arg(world)
    } else {
        Message::new("list.who.in").arg(world).arg(named(&names))
    }
    .into())
})
.within(&WORLDS)
.text("list.who")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_names_those_in_a_world() {
        let town = Town::new("who", &["Arena", "lobby"]);
        for (name, world) in [("Cleo", "arena"), ("Ben", "arena"), ("Anna", "overworld")] {
            town.enter(name, world);
        }
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let (anna, console) = (Somebody::player(town.seen()), Somebody::console(town.seen()));
        // Also a world that is only loaded.
        assert_eq!(typed("/worlds who", &anna), ["overworld: Anna"]);
        assert_eq!(typed("/worlds who world", &console), ["overworld: Anna"]);
        assert_eq!(typed("/worlds who ARENA", &console), ["Arena: Ben, Cleo"]);
        assert_eq!(typed("/worlds who lobby", &anna), ["Nobody is in lobby."]);
        assert_eq!(typed("/worlds who moon", &anna)[0], "There is no world moon.");
        assert_eq!(typed("/worlds who", &console)[0], "Only players are in a world. Name one.");
        for number in 0..60 {
            town.enter(&format!("p{number:02}"), "lobby");
        }
        assert!(typed("/worlds who lobby", &anna)[0].ends_with("p49 and 10 more"));
        assert_eq!(
            typed("/worlds whoall", &anna)[..3],
            ["Players by world", "Arena: Ben, Cleo", "lobby: p00, p01, p02, p03, p04, p05, p06, p07, p08, p09, p10, p11, p12, p13, p14, p15, p16, p17, p18, p19, p20, p21, p22, p23, p24, p25, p26, p27, p28, p29, p30, p31, p32, p33, p34, p35, p36, p37, p38, p39, p40, p41, p42, p43, p44, p45, p46, p47, p48, p49 and 10 more"]
        );
    }
}
