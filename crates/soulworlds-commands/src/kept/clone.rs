//! `/worlds clone`: copies a world.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Required};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::work::{CloneWorld, Resets, Unload};

use crate::seen::asker;
use crate::kind::{KnownWorld, world_of};
use crate::world::{new::NewName, people};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        world: Key = Required(KnownWorld),
        name: (Box<str>, Key) = Required(NewName),
        config: bool = LongSwitch("reset-world-config", None),
        rules: bool = LongSwitch("reset-gamerules", None),
        border: bool = LongSwitch("reset-world-border", None),
        remove_players: bool = LongSwitch("remove-players", Some('r')),
    }
}

pub const COMMAND: Command = Command::new(&["clone"], "soulworlds.core.clone", |given, call| {
    let Input {
        world,
        name: (new_name, key),
        config,
        rules,
        border,
        remove_players,
    } = Input::read(given)?;
    let world = world_of(call, Some(world))?;
    let name = &world.entry.name;
    let resets = Resets {
        config,
        rules,
        border,
    };
    let unload = Unload::new(world.entry.key.clone(), name, people(remove_players));
    let naming = look::naming(&call.own().view, &key);
    let clone = CloneWorld::new(unload, &new_name, key, resets);
    call.own().work(Box::new(clone), asker(call.caller()))?;
    let begun = Message::new("kept.clone.begun").arg(&**name).arg(&*new_name);
    let is_idle = remove_players && world.is_open();
    let stay = is_idle.then(|| Message::new("kept.clone.stay"));
    Ok(std::iter::once(begun).chain(stay).chain(naming).collect::<Vec<_>>().into())
})
.within(&WORLDS)
.text("kept.clone")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};
    use soulworlds_core::work::People;

    use super::*;
    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn it_hands_over_what_was_typed() {
        let town = Town::new("clone", &["Arena", "lobby"]);
        town.edit("lobby", |entry| entry.properties.respawn.respawn_world = "twin".into());
        let typed = |line: &str| {
            let anna = Somebody::player(town.seen());
            type_line(COMMANDS, &format!("/worlds clone {line}"), &anna, &english()).lines
        };
        let told = typed("arena Twin --reset-gamerules");
        assert_eq!(told, ["Arena is being copied to Twin.", "This names it already and means it now: lobby."]);
        let unload = |people| Unload::new(Key::parse("arena").unwrap(), "Arena", people);
        let twin = Key::parse("twin").unwrap();
        let rules = Resets {
            rules: true,
            ..Resets::default()
        };
        let clone = CloneWorld::new(unload(People::Stay), "Twin", twin.clone(), rules);
        assert_eq!(town.asked(), [format!("{clone:?}")]);
        town.open("arena", 1);
        let told = typed("arena Twin --reset-world-config --reset-world-border -r");
        assert_eq!(told[0], "Arena is being copied to Twin.");
        assert_eq!(told[1], "Nobody has to leave a loaded world for that, so --remove-players is not needed.");
        let others = Resets {
            config: true,
            rules: false,
            border: true,
        };
        let clone = CloneWorld::new(unload(People::Leave), "Twin", twin, others);
        assert_eq!(town.asked(), [format!("{clone:?}")]);
        assert_eq!(typed("arena lobby"), ["There is a world lobby already."]);
    }
}
