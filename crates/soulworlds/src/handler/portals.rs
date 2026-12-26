//! Who enters portals of worlds.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{EntityPortal, PlayersCarried, PlayersMoved};
use soulkit_server::sdk::{Concurrent, Load, Priority, Result};
use soulworlds_core::view::Need;

use crate::plugin::SoulWorlds;

/// They rest as long as no loaded world has a portal.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let steps = load.on::<PlayersMoved>().handle(|plugin, ctx, event| {
        plugin.gates.moved(ctx, event);
        Ok(())
    })?;
    wake.add(Need::Portals, steps);
    let rides = load.on::<PlayersCarried>().handle(|plugin, ctx, event| {
        plugin.gates.carried(ctx, event);
        Ok(())
    })?;
    wake.add(Need::Riding, rides);
    // Before the links between worlds, which such a portal has nothing to do with.
    let purple = load
        .on::<EntityPortal>()
        .priority(Priority::LOWEST)
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            plugin.gates.in_purple(event);
            Ok(())
        })?;
    wake.add(Need::Portals, purple);
    Ok(())
}
