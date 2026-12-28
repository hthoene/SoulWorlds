//! `/worlds tp`: takes players somewhere.

use soulkit::arguments;
use soulkit::command::{LongSwitch, OnlinePlayer, Optional, Outcome, Required};
use soulkit::message::Message;
use soulworlds_core::destination::Read;

use super::kinds::{AnyDestination, Travellers};
use super::{TELEPORT_OTHER, TELEPORT_SELF, has_right, is_sender};
use crate::seen::asker;
use crate::{Command, SoulWorlds, Trip, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        players: Option<Vec<OnlinePlayer>> = Optional(Travellers),
        destination: Read = Required(AnyDestination),
        r#unsafe: bool = LongSwitch("unsafe", None),
    }
}

/// The permission depends on the destination, so the command asks for it itself.
pub const COMMAND: Command = Command::new(
    &["tp", "teleport"],
    "soulworlds.teleport.self.w",
    |given, call| {
        let Input {
            players,
            destination,
            r#unsafe,
        } = Input::read(given)?;
        let players = match players {
            Some(players) => players,
            None => vec![super::spawn::sender(call)?],
        };
        let name = destination.name(&call.own().view);
        for (base, is_own) in [(TELEPORT_SELF, true), (TELEPORT_OTHER, false)] {
            if players.iter().any(|one| is_sender(call, one.id) == is_own) {
                has_right(call, &format!("{base}.{}", destination.kind()), &name)?;
            }
        }
        let who = players
            .into_iter()
            .map(|player| (player, destination.clone()));
        let trip = Trip {
            who: who.collect(),
            is_unsafe: r#unsafe,
        };
        call.own().travel.go(trip, asker(call.caller()));
        // Each of them is told once they are there, or why they are not.
        Ok(Outcome::Reply(Vec::<Message>::new()))
    },
)
.within(&WORLDS)
.familiar(&["wtp"])
.asks_itself()
.text("travel.tp")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::command::OnlinePlayer;
    use soulkit::command::caller::NoSelection;
    use soulkit::testing::{Somebody, complete_line, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    fn typed(line: &str, who: &Somebody<crate::SoulWorlds>) -> Vec<String> {
        type_line(COMMANDS, line, who, &english()).lines
    }

    #[test]
    fn it_takes_oneself_or_others() {
        let town = Town::new("tp", &["Arena", "lobby"]);
        town.enter("Ben", "arena");
        let (anna, console) = (Somebody::player(town.seen()), Somebody::console(town.seen()));
        for (line, who, asked) in [
            ("/worlds tp arena", &anna, "Anna w Arena"),
            ("/wtp w:arena:n --unsafe", &anna, "Anna w Arena unsafe"),
            ("/worlds teleport Ben,Anna lobby", &anna, "Ben w lobby, Anna w lobby"),
            ("/wtp @s pl:Ben", &anna, "Anna pl Ben"),
            ("/wtp @a e:arena:1,2,3", &console, "Ben e Arena"),
        ] {
            assert_eq!(typed(line, who), [""; 0], "{line}");
            assert_eq!(town.asked(), [asked], "{line}");
        }
        for (line, who, answer) in [
            ("/wtp arena", &console, "Name the players who shall go."),
            ("/wtp Kim arena", &anna, "This player is not online."),
            ("/wtp @s arena", &console, "This stands for nobody here."),
            ("/wtp Ben,@a[tag=x] arena", &anna, "A selector with conditions is only for a command that is typed."),
            ("/wtp moon", &anna, "There is no world moon."),
            ("/wtp e:arena:1,2", &anna, "“1,2” is no place. Type it as x,y,z."),
        ] {
            assert_eq!(typed(line, who)[0], answer, "{line}");
            assert_eq!(town.asked(), [""; 0], "{line}");
        }
        town.configure("teleport.concurrent-teleport-limit", "1");
        let anna = Somebody::player(town.seen());
        assert_eq!(typed("/wtp Ben,Anna lobby", &anna)[0], "One command takes at most 1 players.");
    }

    #[test]
    fn the_server_reads_selectors_with_conditions() {
        let town = Town::new("tp-selectors", &["Arena"]);
        town.enter("Ben", "arena");
        let mut anna = Somebody::player(town.seen());
        let one = |id, name: &str| OnlinePlayer { id, name: name.to_owned() };
        let selectors = [
            (r#"@a[name="a b",tag=x,nbt={a:1}]"#, Ok(vec![one(2, "Ben"), one(9, "Hidden")])),
            ("@a[tag=hidden]", Ok(vec![one(9, "Hidden")])),
            ("@a[tag=no]", Err(NoSelection::Denied)),
            ("@e", Err(NoSelection::Unreadable("Only players".to_owned()))),
        ];
        anna.selectors = selectors.map(|(text, found)| (text.to_owned(), found)).into();
        let line = r#"/wtp @a[name="a b",tag=x,nbt={a:1}],Anna arena"#;
        assert_eq!(typed(line, &anna), [""; 0]);
        assert_eq!(town.asked(), ["Ben w Arena, Anna w Arena"]);
        assert_eq!(typed("/wtp @p arena", &anna), [""; 0]);
        assert_eq!(town.asked(), ["Anna w Arena"]);
        for (selector, answer) in [
            ("@a[tag=hidden]", "This stands for nobody here."),
            ("@a[tag=no]", "You may not use selectors with conditions."),
            ("Ben,@e", "The server cannot read this: Only players"),
        ] {
            assert_eq!(typed(&format!("/wtp {selector} arena"), &anna)[0], answer, "{selector}");
        }
    }

    #[test]
    fn the_right_depends_on_the_destination() {
        let town = Town::new("tp-rights", &["Arena"]);
        town.enter("Ben", "arena");
        let anna = |denied: &str| Somebody::player(town.seen()).without(denied);
        for (denied, line) in [
            ("soulworlds.teleport.self.w", "/wtp arena"),
            ("soulworlds.teleport.self.w.arena", "/wtp arena"),
            ("soulworlds.teleport.other.w.arena", "/wtp Ben arena"),
            ("soulworlds.teleport.self.pl.ben", "/wtp pl:Ben"),
        ] {
            assert_eq!(
                typed(line, &anna(denied))[0],
                format!("For this you need the permission {denied}.")
            );
        }
        assert_eq!(typed("/wtp Ben arena", &anna("soulworlds.teleport.self.w")), [""; 0]);
        town.configure("teleport.use-finer-teleport-permissions", "false");
        assert_eq!(typed("/wtp arena", &anna("soulworlds.teleport.self.w.arena")), [""; 0]);
    }

    #[test]
    fn suggestions_know_all_kinds_unless_a_setting_forbids_it() {
        let town = Town::new("tp-offers", &["Arena"]);
        town.enter("Ben", "arena");
        let offered = |line| complete_line(COMMANDS, line, &Somebody::player(town.seen()));
        let all = offered("/wtp ");
        for one in ["Arena", "w:Arena", "e:@here", "pl:Ben", "r:@self", "Ben", "@a"] {
            assert!(all.contains(&format!("/wtp {one}")), "{one}: {all:?}");
        }
        assert_eq!(offered("/wtp e:Ar"), ["/wtp e:Arena:10,64,-5"]);
        town.configure("command.simplified-destination-tab-completion", "true");
        assert_eq!(offered("/wtp e:"), [""; 0]);
    }
}
