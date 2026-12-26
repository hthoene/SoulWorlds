//! `/worlds remove`: forgets a world and leaves its folder.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Required};
use soulworlds_core::name::Key;
use soulworlds_core::work::{Remove, Unload};

use crate::kind::{KnownWorld, world_of};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Key = Required(KnownWorld),
        remove_players: bool = LongSwitch("remove-players", Some('r')),
        no_save: bool = LongSwitch("no-save", None),
        keep_loaded: bool = LongSwitch("keep-loaded", None),
        no_unload: bool = LongSwitch("no-unload-bukkit-world", None),
    }
}

pub const COMMAND: Command = Command::new(&["remove"], "soulworlds.core.remove", |given, call| {
    let given = Input::read(given)?;
    let world = world_of(call, Some(given.world))?;
    let (key, name) = (world.entry.key.clone(), &world.entry.name);
    let remove = if given.keep_loaded || given.no_unload {
        Remove::only_forget(key, name)
    } else {
        let unload = Unload::new(key, name, super::people(given.remove_players));
        Remove::new(if given.no_save {
            unload.without_saving()
        } else {
            unload
        })
    };
    super::begin(call, remove, "world.remove.begun", name)
})
.within(&WORLDS)
.text("world.remove")
.takes(Input::PARAMS);
