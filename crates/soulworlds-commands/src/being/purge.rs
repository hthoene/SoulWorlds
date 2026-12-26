//! `/worlds purge-entities`: removes what may not appear in a world.

use soulkit::arguments;
use soulkit::command::{LongSwitch, Optional};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::rule::Purge;

use crate::seen::asker;
use crate::kind::{KnownWorld, open_world_of};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
        also_named: bool = LongSwitch("also-named", None),
    }
}

pub const COMMAND: Command = Command::new(&["purge-entities"], "soulworlds.core.purge", |given, call| {
    let Input { world, also_named } = Input::read(given)?;
    let world = open_world_of(call, world)?;
    let name = &*world.entry.name;
    if world.entry.properties.spawning.lets_all() {
        return Err(Message::new("being.purge.lets-all").arg(name).into());
    }
    let purge = Purge {
        kinds: None,
        with_named: also_named,
    };
    call.own().server.purge(&world.entry.key, purge, asker(call.caller()))?;
    Ok(Message::new("being.purge.begun").arg(name).into())
})
.within(&WORLDS)
.text("being.purge")
.takes(Input::PARAMS);
