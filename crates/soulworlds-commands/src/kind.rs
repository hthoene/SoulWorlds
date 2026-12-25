//! Worlds as arguments.

use soulkit::command::caller::WorldName;
use soulkit::command::{Call, Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::view::World;
use soulworlds_core::world::property::{Choice, Properties, Property};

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
        offer_worlds(|_| true, caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("kind.world")
    }
}

/// The same, where only worlds that are so are offered. Another one gets the answer why not.
#[derive(Clone, Copy, Debug)]
pub struct KnownWorldThat(pub fn(&World) -> bool);

impl Kind<SoulWorlds> for KnownWorldThat {
    type Value = Key;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Key, Fault> {
        KnownWorld.parse(text, caller)
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        offer_worlds(self.0, caller, offers);
    }

    fn explain(&self) -> Message {
        Kind::explain(&KnownWorld)
    }
}

fn offer_worlds(
    is_wanted: impl Fn(&World) -> bool,
    caller: &dyn Caller<SoulWorlds>,
    offers: &mut Offers<'_>,
) {
    each_known(is_wanted, caller, |name| offers.add(name));
}

/// The names of the worlds that are so and that the sender may see.
fn each_known(
    is_wanted: impl Fn(&World) -> bool,
    caller: &dyn Caller<SoulWorlds>,
    mut name: impl FnMut(&str),
) {
    let view = &caller.own().view;
    let worlds = view.worlds().iter().filter(|world| is_wanted(world));
    for world in worlds.filter(|world| look::is_shown(world, caller)) {
        name(&look::typed_name(view, world));
    }
}

/// Offers what a property can be.
pub fn offer_values(
    property: &Property<Properties>,
    caller: &dyn Caller<SoulWorlds>,
    offers: &mut Offers<'_>,
) {
    for choice in property.choices() {
        match choice {
            Choice::Word(word) => offers.add(word),
            Choice::World => offer_worlds(|_| true, caller, offers),
            // The server knows them, and nobody has asked for a list of them yet.
            Choice::Being | Choice::Item => {}
        }
    }
}

/// Several worlds with commas between them, or `*` for all loaded ones.
#[derive(Clone, Copy, Debug)]
pub struct SomeWorlds;

impl Kind<SoulWorlds> for SomeWorlds {
    type Value = Vec<Key>;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Vec<Key>, Fault> {
        if text == "*" {
            let worlds = caller.own().view.worlds().iter();
            let loaded = worlds.filter(|world| world.is_open());
            return Ok(loaded.map(|world| world.entry.key.clone()).collect());
        }
        let mut keys = Vec::new();
        let mut start = 0;
        for part in text.split(',') {
            let end = start + part.len();
            let key = KnownWorld.parse(part, caller);
            let key = key.map_err(|fault| Fault::new(start..end, fault.what))?;
            if !keys.contains(&key) {
                keys.push(key);
            }
            start = end + 1;
        }
        Ok(keys)
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        offers.from(offers.typed.rfind(',').map_or(0, |comma| comma + 1));
        offers.add("*");
        offer_worlds(World::is_open, caller, offers);
    }

    fn explain(&self) -> Message {
        Message::new("kind.worlds")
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
        each_known(|_| true, caller, &mut name);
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

/// The same for a command that needs a loaded one.
pub fn open_world_of(call: &Call<'_, SoulWorlds>, named: Option<Key>) -> Result<World, Message> {
    let world = world_of(call, named)?;
    if world.is_open() {
        Ok(world)
    } else {
        Err(Message::new("travel.not-loaded").arg(&*world.entry.name))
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
