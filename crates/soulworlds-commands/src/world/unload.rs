//! `/worlds unload`: unloads a world, which stays known.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Required};
use soulworlds_core::name::Key;
use soulworlds_core::work::Unload;

use crate::kind::{KnownWorldThat, world_of};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Key = Required(KnownWorldThat(super::is_loaded)),
        remove_players: bool = LongSwitch("remove-players", Some('r')),
        no_save: bool = LongSwitch("no-save", None),
    }
}

pub const COMMAND: Command = Command::new(&["unload"], "soulworlds.core.unload", |given, call| {
    let given = Input::read(given)?;
    let world = world_of(call, Some(given.world))?;
    let name = &world.entry.name;
    let mut unload = Unload::new(world.entry.key.clone(), name, super::people(given.remove_players));
    if given.no_save {
        unload = unload.without_saving();
    }
    super::begin(call, unload, "world.unload.begun", name)
})
.within(&WORLDS)
.text("world.unload")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};
    use soulworlds_core::name::Key;
    use soulworlds_core::work::{Check, Load, People, Remove, Unload};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn worlds_come_and_go_as_typed() {
        let town = Town::new("unload", &["Arena", "lobby"]);
        town.open("arena", 1);
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let unload = |people| Unload::new(Key::parse("arena").unwrap(), "Arena", people);
        let expect = |line: &str, answer: &str, operation: String| {
            assert_eq!(typed(line), [answer], "{line}");
            assert_eq!(town.asked(), [operation], "{line}");
        };
        let begun = "Arena is being unloaded.";
        expect("/worlds unload arena", begun, format!("{:?}", unload(People::Stay)));
        expect(
            "/worlds unload arena -r --no-save",
            begun,
            format!("{:?}", unload(People::Leave).without_saving()),
        );
        let begun = "Arena is being removed.";
        expect(
            "/worlds remove arena --remove-players",
            begun,
            format!("{:?}", Remove::new(unload(People::Leave))),
        );
        let forget = Remove::only_forget(Key::parse("arena").unwrap(), "Arena");
        for word in ["keep-loaded", "no-unload-bukkit-world"] {
            expect(&format!("/worlds remove arena --{word}"), begun, format!("{forget:?}"));
        }
        let load = Load::new(Key::parse("lobby").unwrap(), "lobby", Check::Skipped);
        expect(
            "/worlds load lobby --skip-folder-check",
            "lobby is being loaded.",
            format!("{load:?}"),
        );
        assert_eq!(typed("/worlds load arena"), ["Arena is loaded already."]);
        assert_eq!(typed("/worlds unload lobby"), ["lobby is not loaded."]);
        assert_eq!(town.asked(), Vec::<String>::new());
        let worlds = |line| complete_line(COMMANDS, line, &anna).swap_remove(0);
        assert_eq!(worlds("/worlds load "), "/worlds load lobby");
        assert_eq!(worlds("/worlds unload "), "/worlds unload Arena");
    }
}
