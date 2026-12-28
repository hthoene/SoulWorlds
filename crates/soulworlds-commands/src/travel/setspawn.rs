//! `/worlds setspawn`: puts the spawn of a world somewhere else.

use soulkit::arguments;
use soulkit::command::{Optional, Outcome};
use soulkit::message::Message;
use soulworlds_core::destination::Place;

use super::kinds::{OnePlace, place_of};
use crate::seen::asker;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        location: Option<Place> = Optional(OnePlace),
    }
}

pub const COMMAND: Command =
    Command::new(&["setspawn"], "soulworlds.core.spawn.set", |given, call| {
        let place = place_of(call.caller(), Input::read(given)?.location)?;
        call.own().travel.set_spawn(place, asker(call.caller()));
        // The answer comes from the world, which has to look at the place first.
        Ok(Outcome::Reply(Vec::<Message>::new()))
    })
    .within(&WORLDS)
    .text("travel.setspawn")
    .takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_is_where_one_stands_or_what_is_typed() {
        let town = Town::new("setspawn", &["Arena"]);
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let (anna, console) = (Somebody::player(town.seen()), Somebody::console(town.seen()));
        assert_eq!(typed("/worlds setspawn", &anna), [""; 0]);
        assert_eq!(typed("/worlds setspawn arena:1,2.5,3,10,90", &console), [""; 0]);
        assert_eq!(
            town.asked(),
            ["spawn overworld [10.5, 64.0, -4.5] 0 0", "spawn arena [1.0, 2.5, 3.0] 10 90"]
        );
        assert_eq!(typed("/worlds setspawn", &console), ["Type the place as world:x,y,z."]);
        assert!(typed("/worlds setspawn 1,2,3", &console)[0].starts_with("Name the world"));
    }
}
