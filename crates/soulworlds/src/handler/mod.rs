//! The events, one file per topic: event in, question to the core, answer out.

mod advancements;
mod arriving;
mod beings;
mod coming;
mod fighting;
mod filling;
mod healing;
mod hunger;
mod lighting;
mod links;
mod menus;
mod portals;
mod teleports;
mod weather;

use soulkit_server::Wake;
use soulkit_server::sdk::{Concurrent, Ctx, Load, Result, Uuid, WorldHandle};
use soulworlds_core::view::{Need, Rule};

use crate::opened::number;
use crate::plugin::SoulWorlds;

/// Subscribes to the events of a topic, and says which of its handlers rest until a world needs
/// them.
type Register = fn(&mut Load<SoulWorlds, Concurrent>, &mut Wake<Need>) -> Result<()>;

/// All topics, by the function `register` of their file.
const TOPICS: &[Register] = &[
    advancements::register,
    // Before arriving: what somebody carries changes before their game mode.
    coming::register,
    arriving::register,
    beings::register,
    fighting::register,
    filling::register,
    healing::register,
    hunger::register,
    lighting::register,
    links::register,
    menus::register,
    portals::register,
    teleports::register,
    weather::register,
];

/// Subscribes to all of them.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    TOPICS.iter().try_for_each(|register| register(load, wake))
}

impl SoulWorlds {
    /// Whether a rule holds in a loaded world.
    fn has(&self, world: WorldHandle, rule: Rule) -> bool {
        self.worlds.read().rules(number(world)).has(rule)
    }

    /// Whether it holds where a being is.
    fn has_at(&self, ctx: &Ctx<'_>, being: Uuid, rule: Rule) -> bool {
        let at = ctx.entity(being).location();
        at.is_ok_and(|at| self.has(at.world, rule))
    }
}
