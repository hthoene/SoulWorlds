//! `/worlds delete`: deletes a world, which is kept for a while.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Required};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::work::{Delete, Unload};

use super::{Sure, lasting};
use crate::kind::{KnownWorld, world_of};
use crate::world::people;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Key = Required(KnownWorld),
        remove_players: bool = LongSwitch("remove-players", Some('r')),
        now: bool = LongSwitch("now", None),
    }
}

pub const COMMAND: Command = Command::new(&["delete"], "soulworlds.core.delete", |given, call| {
    let given = Input::read(given)?;
    let world = world_of(call, Some(given.world))?;
    let name = &world.entry.name;
    let unload = Unload::new(world.entry.key.clone(), name, people(given.remove_players));
    let is_for_good = given.now || call.own().view.settings.deleted_worlds.keep_for == 0;
    let (operation, why) = if is_for_good {
        (Delete::new(unload).for_good(), Message::new("kept.delete.sure-now"))
    } else {
        (Delete::new(unload), lasting(call, "kept.delete.sure", "kept.delete.sure-now"))
    };
    let sure = Sure {
        operation,
        why: why.arg(&**name),
        begun: Message::new("kept.delete.begun").arg(&**name),
        sends_away: given.remove_players,
        world,
    };
    sure.ask(call, is_for_good)
})
.within(&WORLDS)
.text("kept.delete")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};
    use soulworlds_core::work::People;

    use super::*;
    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_names_what_is_lost_and_asks_again_if_that_changes() {
        let town = Town::new("delete", &["Arena", "overworld"]);
        let anna = Somebody::player(town.seen());
        let typed = |line: &str, who: &_| type_line(COMMANDS, line, who, &english()).lines;
        let unload = |people| Unload::new(Key::parse("arena").unwrap(), "Arena", people);
        let asked = typed("/worlds delete arena", &anna);
        assert_eq!(
            asked[0],
            "Delete Arena? It is kept for 24 hours. It takes 12 MB. Players with their last \
             position or bed there: at least 3."
        );
        assert_eq!(typed("/worlds confirm 123", &anna), ["Arena is being deleted."]);
        assert_eq!(town.asked(), [format!("{:?}", Delete::new(unload(People::Stay)))]);

        let asked = typed("/worlds delete arena --now", &anna);
        assert!(asked[0].starts_with("Delete Arena for good? Nothing brings it back."), "{asked:?}");
        typed("/worlds confirm 123", &anna);
        assert_eq!(town.asked(), [format!("{:?}", Delete::new(unload(People::Stay)).for_good())]);
        town.configure("deleted-worlds.keep-for", "0");
        let anna = Somebody::player(town.seen());
        assert!(typed("/worlds delete arena", &anna)[0].starts_with("Delete Arena for good?"));

        assert_eq!(
            typed("/worlds delete overworld", &anna),
            ["The main world, its Nether and its End are always loaded, so they can be neither deleted nor made anew."]
        );
        town.open("arena", 1);
        town.enter("Ben", "arena");
        let anna = Somebody::player(town.seen());
        let refused = "There are players in Arena: Ben. --remove-players sends them away first.";
        assert_eq!(typed("/worlds delete arena", &anna), [refused]);
        assert!(typed("/worlds delete arena -r", &anna)[0].starts_with("Delete Arena"));
        town.enter("Cleo", "arena");
        assert_ne!(typed("/worlds confirm 123", &anna), ["Arena is being deleted."]);
        assert_eq!(town.asked(), Vec::<String>::new());
    }
}
