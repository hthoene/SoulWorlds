//! `/worlds import`: takes in a world whose folder is there.

use soulkit::arguments;
use soulkit::command::{LongSetting, LongSwitch, Required};
use soulworlds_core::name::Key;
use soulworlds_core::work::{Check, Import};
use soulworlds_core::world::{Entry, Environment};

use super::generator::Generator;
use super::new::{ENVIRONMENT, NewName};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        name: (Box<str>, Key) = Required(NewName),
        environment: Environment = Required(ENVIRONMENT),
        generator: Option<Box<str>> = LongSetting("generator", None, Generator),
        no_adjust_spawn: bool = LongSwitch("no-adjust-spawn", None),
        skip_folder_check: bool = LongSwitch("skip-folder-check", None),
    }
}

pub const COMMAND: Command = Command::new(&["import"], "soulworlds.core.import", |given, call| {
    let given = Input::read(given)?;
    let (name, key) = given.name;
    let mut entry = Entry::new(&*name, key, given.environment);
    entry.generator = given.generator.unwrap_or_default();
    entry.properties.respawn.adjust_spawn = !given.no_adjust_spawn;
    let import = Import::new(entry, check(given.skip_folder_check));
    super::begin(call, import, "world.import.begun", &name)
})
.within(&WORLDS)
.text("world.import")
.takes(Input::PARAMS);

/// What `--skip-folder-check` says.
pub const fn check(skip: bool) -> Check {
    if skip { Check::Skipped } else { Check::Folder }
}
