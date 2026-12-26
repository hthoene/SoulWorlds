//! `/worlds load`: loads a world that is known.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Required};
use soulworlds_core::name::Key;
use soulworlds_core::work::Load;

use super::import::check;
use crate::kind::{KnownWorldThat, world_of};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Key = Required(KnownWorldThat(super::is_unloaded)),
        skip_folder_check: bool = LongSwitch("skip-folder-check", None),
    }
}

pub const COMMAND: Command = Command::new(&["load"], "soulworlds.core.load", |given, call| {
    let given = Input::read(given)?;
    let world = world_of(call, Some(given.world))?;
    let name = &world.entry.name;
    let load = Load::new(world.entry.key.clone(), name, check(given.skip_folder_check));
    super::begin(call, load, "world.load.begun", name)
})
.within(&WORLDS)
.text("world.load")
.takes(Input::PARAMS);
