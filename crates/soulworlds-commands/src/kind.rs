//! Worlds as arguments.

use soulkit::command::caller::WorldName;
use soulkit::command::{Call, Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::view::World;

use crate::{SoulWorlds, look};

/// A world SoulWorlds knows, loaded or not, by name, key or alias.
#[derive(Clone, Copy, Debug)]
pub struct KnownWorld;

impl Kind<SoulWorlds> for KnownWorld {
    type Value = Key;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Key, Fault> {
        let world = caller.own().view.find(text);
        let key = world.map(|world| world.entry.key.clone());
        key.ok_or_else(|| Fault::all(text, Message::new("kind.no-world").arg(text)))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        Self::each(caller, |name| offers.add(name));
    }

    fn explain(&self) -> Message {
        Message::new("kind.world")
    }
}

impl KnownWorld {
    fn each(caller: &dyn Caller<SoulWorlds>, mut name: impl FnMut(&str)) {
        let view = &caller.own().view;
        for world in view
            .worlds()
            .iter()
            .filter(|world| look::is_shown(world, caller))
        {
            name(&look::typed_name(view, world));
        }
    }
}

/// The same, or a loaded one SoulWorlds does not know.
#[derive(Clone, Copy, Debug)]
pub struct AnyWorld;

impl Kind<SoulWorlds> for AnyWorld {
    type Value = Key;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Key, Fault> {
        KnownWorld.parse(text, caller).or_else(|fault| {
            let worlds = caller.worlds();
            let loaded = WorldName::find(&worlds, text);
            loaded.and_then(|world| Key::parse(&world.id)).ok_or(fault)
        })
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        Self::each(caller, |name| offers.add(name));
    }

    fn explain(&self) -> Message {
        Message::new("kind.world")
    }
}

impl AnyWorld {
    /// The names of all worlds the sender may see.
    pub fn each(caller: &dyn Caller<SoulWorlds>, mut name: impl FnMut(&str)) {
        KnownWorld::each(caller, &mut name);
        let worlds = caller.worlds();
        for world in &worlds {
            let is_known =
                Key::parse(&world.id).is_some_and(|key| caller.own().view.get(&key).is_some());
            if !is_known {
                name(&world.usual(&worlds));
            }
        }
    }
}

/// The key of the world a command is about: the one that was named, or the one the sender is in.
pub fn key_of(call: &Call<'_, SoulWorlds>, named: Option<Key>) -> Result<Key, Message> {
    if let Some(key) = named {
        return Ok(key);
    }
    let id = call.world(None)?;
    Key::parse(&id).ok_or_else(|| Message::new("kind.unknown-here").arg(id))
}

/// The same for a command only worlds have that SoulWorlds knows.
pub fn world_of(call: &Call<'_, SoulWorlds>, named: Option<Key>) -> Result<World, Message> {
    let key = key_of(call, named)?;
    let world = call.own().view.get(&key).cloned();
    world.ok_or_else(|| Message::new("kind.unknown-here").arg(key.short()))
}
