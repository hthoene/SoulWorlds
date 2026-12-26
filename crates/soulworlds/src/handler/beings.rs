//! Beings that may not appear in a world.

use soulkit_server::Wake;
use soulkit_server::sdk::abi::events::spawn_reason;
use soulkit_server::sdk::event::{EntitySpawn, Event as _, PreCreatureSpawn};
use soulkit_server::sdk::{Concurrent, Key, Load, Result, WorldHandle};
use soulworlds_core::view::{Need, Rule};

use crate::keep::kinds;
use crate::opened::number;
use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    // Before the server makes the being at all, which is cheaper.
    let attempts =
        load.on::<PreCreatureSpawn>()
            .ignore_cancelled()
            .handle(|plugin, _, event| {
                if is_refused(plugin, event.at().world, Key::from_raw(event.kind())) {
                    event.cancel();
                }
                Ok(())
            })?;
    wake.add(Need::Beings, attempts);
    let beings = load
        .on::<EntitySpawn>()
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            // Somebody wants these, or they have been there before as another being, in another
            // world or in a bucket.
            let is_meant = matches!(
                event.reason(),
                spawn_reason::PLUGIN
                    | spawn_reason::COMMAND
                    | spawn_reason::CONVERSION
                    | spawn_reason::DIMENSION_TRAVEL
                    | spawn_reason::BUCKET
            );
            if !is_meant && is_refused(plugin, event.at().world, Key::from_raw(event.kind())) {
                event.cancel();
            }
            Ok(())
        })?;
    wake.add(Need::Beings, beings);
    Ok(())
}

fn is_refused(plugin: &SoulWorlds, world: WorldHandle, kind: Key) -> bool {
    let view = plugin.worlds.read();
    let number = number(world);
    if !view.rules(number).has(Rule::PicksBeings) {
        return false;
    }
    let (Some(world), Some((beings, name))) = (view.at(number), kinds::of(kind)) else {
        return false;
    };
    !world.entry.properties.spawning.lets(*beings, name)
}
