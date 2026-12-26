//! The types of beings with the kind the game counts them as.

use std::collections::HashMap;
use std::sync::OnceLock;

use soulkit_server::sdk::abi::data::mob_category;
use soulkit_server::sdk::{Key, raw, registry_entries};
use soulworlds_core::world::property::Beings;

/// By the server's number for the type. They do not change while it runs.
static KINDS: OnceLock<HashMap<u32, (Beings, Box<str>)>> = OnceLock::new();

/// The kind and the name of a type.
pub fn of(kind: Key) -> Option<&'static (Beings, Box<str>)> {
    KINDS.get_or_init(all).get(&kind.raw())
}

fn all() -> HashMap<u32, (Beings, Box<str>)> {
    let names = registry_entries("minecraft:entity_type").unwrap_or_default();
    let one = |name: String| {
        let kind = Key::of(&name).ok()?.raw();
        let beings = match raw::data::entity_type(kind).ok()?.category {
            mob_category::MONSTER => Beings::Monster,
            mob_category::CREATURE => Beings::Animal,
            mob_category::AMBIENT => Beings::Ambient,
            mob_category::AXOLOTLS => Beings::Axolotl,
            mob_category::UNDERGROUND_WATER_CREATURE => Beings::WaterUndergroundCreature,
            mob_category::WATER_CREATURE => Beings::WaterAnimal,
            mob_category::WATER_AMBIENT => Beings::WaterAmbient,
            _ => Beings::Misc,
        };
        Some((kind, (beings, name.into())))
    };
    names.into_iter().filter_map(one).collect()
}
