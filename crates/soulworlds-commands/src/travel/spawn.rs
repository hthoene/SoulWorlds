//! `/worlds spawn`: to the spawn of the world somebody is in.

use soulkit::arguments;
use soulkit::command::{Call, LongSwitch, OnlinePlayer, Optional, Outcome};
use soulkit::message::Message;
use soulworlds_core::destination::spawn_of;

use super::kinds::Travellers;
use super::{SPAWN_OTHER, SPAWN_SELF, has_right, is_sender};
use crate::seen::asker;
use crate::{Command, SoulWorlds, Trip, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        players: Option<Vec<OnlinePlayer>> = Optional(Travellers),
        r#unsafe: bool = LongSwitch("unsafe", None),
    }
}

/// The permission depends on who goes, so the command asks for it itself.
pub const COMMAND: Command = Command::new(&["spawn"], SPAWN_SELF, |given, call| {
    let Input { players, r#unsafe } = Input::read(given)?;
    let players = match players {
        Some(players) => players,
        None => vec![sender(call)?],
    };
    let seen = call.own();
    let mut who = Vec::new();
    for player in players {
        // They have just joined or left.
        let here = seen.travel.here(player.id);
        let gone = || Message::new("travel.nowhere").arg(&*player.name);
        let world = here.ok_or_else(gone)?.world;
        let right = if is_sender(call, player.id) {
            SPAWN_SELF
        } else {
            SPAWN_OTHER
        };
        has_right(call, right, &look::name(&seen.view, &world))?;
        who.push((player, spawn_of(world)));
    }
    let trip = Trip {
        who,
        is_unsafe: r#unsafe,
    };
    seen.travel.go(trip, asker(call.caller()));
    Ok(Outcome::Reply(Vec::<Message>::new()))
})
.within(&WORLDS)
.familiar(&["wspawn"])
.asks_itself()
.text("travel.spawn")
.takes(Input::PARAMS);

/// The sender, if they are a player.
pub fn sender(call: &Call<'_, SoulWorlds>) -> Result<OnlinePlayer, Message> {
    let players = call.caller().players().into_iter();
    let mut own = players.filter(|one| is_sender(call, one.id));
    own.next()
        .ok_or_else(|| Message::new("travel.name-players"))
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn everybody_goes_to_the_spawn_of_their_own_world() {
        let town = Town::new("spawn", &["Arena", "overworld"]);
        town.enter("Ben", "arena");
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let anna = Somebody::player(town.seen());
        assert_eq!(typed("/wspawn", &anna), [""; 0]);
        assert_eq!(typed("/worlds spawn Ben,@s --unsafe", &anna), [""; 0]);
        assert_eq!(town.asked(), ["Anna w overworld", "Ben w Arena unsafe, Anna w overworld unsafe"]);
        let console = Somebody::console(town.seen());
        assert_eq!(typed("/wspawn", &console), ["Name the players who shall go."]);
        let without = anna.without("soulworlds.core.spawn.other.arena");
        assert!(typed("/wspawn Ben", &without)[0].contains("core.spawn.other.arena"));
        assert_eq!(town.asked(), [""; 0]);
    }
}
