//! What a world needs before its first chunk, and what somebody gets who comes to one.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{
    PlayerChangeWorld, PlayerGameModeChange, PlayerJoin, PlayerRespawn, WorldInit,
};
use soulkit_server::sdk::{Concurrent, Load, Priority, Result, World};
use soulworlds_core::view::{Need, Rule};

use crate::plugin::SoulWorlds;

/// All but the last are always awake: nearly every world has a game mode, and nobody arrives often.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    // Within our own call for the worlds the server waits for at the start.
    load.on::<WorldInit>()
        .nested()
        .handle(|plugin, ctx, event| {
            plugin.keeper.begins(ctx, World(event.world()));
            Ok(())
        })?;
    // Early, so that others can still give something else.
    load.on::<PlayerJoin>()
        .priority(Priority::LOWEST)
        .handle(|plugin, ctx, event| {
            plugin.keeper.arrives(ctx, event.player());
            Ok(())
        })?;
    // Whoever is taken along on a vehicle changes the world within our own call.
    load.on::<PlayerChangeWorld>()
        .priority(Priority::LOWEST)
        .nested()
        .handle(|plugin, ctx, event| {
            plugin.keeper.arrives(ctx, event.player());
            Ok(())
        })?;
    load.on::<PlayerRespawn>()
        .priority(Priority::LOWEST)
        .handle(|plugin, ctx, event| {
            if event.from() != event.to().world {
                plugin.keeper.arrives(ctx, event.player());
            }
            Ok(())
        })?;
    let modes = load
        .on::<PlayerGameModeChange>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        // Also when the game mode of the world itself has just been given.
        .nested()
        .handle(|plugin, ctx, event| {
            if plugin.has_at(ctx, event.player(), Rule::LetsFly) {
                plugin.keeper.lets_fly(event.player());
            }
            Ok(())
        })?;
    wake.add(Need::Flight, modes);
    Ok(())
}
