//! What portals of worlds are filled with.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{BlockFluidFlow, BlockPhysics, PlayerBucket, PlayerInteract};
use soulkit_server::sdk::{Concurrent, Load, Result};
use soulworlds_core::view::Need;

use crate::plugin::SoulWorlds;

/// Buckets as long as a loaded world has a portal, the others only while one is filled so.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let buckets = load
        .on::<PlayerBucket>()
        .ignore_cancelled()
        .handle(|plugin, ctx, event| {
            plugin.gates.bucket(ctx, event);
            Ok(())
        })?;
    wake.add(Need::Filling, buckets);
    let clicks = load
        .on::<PlayerInteract>()
        .ignore_cancelled()
        .handle(|plugin, ctx, event| {
            plugin.gates.light(ctx, event);
            Ok(())
        })?;
    wake.add(Need::Filling, clicks);
    let purple = load
        .on::<BlockPhysics>()
        .ignore_cancelled()
        .batched()
        .handle(|plugin, _, event| {
            plugin.gates.holds(event);
            Ok(())
        })?;
    wake.add(Need::Purple, purple);
    let fluids = load
        .on::<BlockFluidFlow>()
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            plugin.gates.flows(event);
            Ok(())
        })?;
    wake.add(Need::Fluids, fluids);
    Ok(())
}
