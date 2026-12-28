//! Where players appear, and what is noted with them about the worlds they are in. Nobody joins, dies
//! or changes the world often, so all but the last ones are always awake.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{
    PlayerChangeWorld, PlayerConnectionClose, PlayerDeath, PlayerGameModeChange, PlayerJoin,
    PlayerLeave, PlayerPreLogin, PlayerRespawn, PlayerRespawnLocation, PlayerSpawnChange,
    PlayerSpawnLocation, PlayerTeleport, SpawnChange,
};
use soulkit_server::sdk::{Concurrent, Load, Priority, Result, World};
use soulworlds_core::view::Need;

use crate::plugin::SoulWorlds;
use crate::usage::timed;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    // Last, for nobody who is refused.
    load.on::<PlayerPreLogin>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            plugin.players.expect(event.player());
            Ok(())
        })?;
    load.on::<PlayerConnectionClose>()
        .handle(|plugin, _, event| {
            if !event.joined() {
                plugin.players.gave_up(event.player());
            }
            Ok(())
        })?;
    // Early, so that others can still choose another place.
    load.on::<PlayerSpawnLocation>()
        .priority(Priority::LOWEST)
        .handle(|plugin, _, event| {
            plugin.players.appears(event);
            Ok(())
        })?;
    load.on::<PlayerJoin>()
        .priority(Priority::LOWEST)
        .handle(|plugin, ctx, event| {
            timed("admin.usage.arrive", || {
                plugin.players.joined(ctx, event.player());
            });
            Ok(())
        })?;
    load.on::<PlayerChangeWorld>()
        .priority(Priority::LOWEST)
        .nested()
        .handle(|plugin, ctx, event| {
            #[cfg(feature = "trial")]
            let _timed = crate::trial::Timed::new();
            let to = ctx.entity(event.player()).location()?.world;
            plugin.rests.left(event.from());
            timed("admin.usage.arrive", || {
                plugin.players.came(ctx, event.player(), World(to));
            });
            Ok(())
        })?;
    load.on::<PlayerLeave>().handle(|plugin, ctx, event| {
        plugin
            .rests
            .left(ctx.entity(event.player()).location()?.world);
        plugin.players.leaves(ctx, event.player());
        Ok(())
    })?;
    load.on::<PlayerSpawnChange>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .nested()
        .handle(|plugin, _, event| {
            plugin.players.moves_point(event.player());
            Ok(())
        })?;
    load.on::<PlayerDeath>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .handle(|plugin, ctx, event| {
            timed("admin.usage.arrive", || {
                plugin.players.died(ctx, event.player());
            });
            Ok(())
        })?;
    load.on::<PlayerRespawnLocation>()
        .priority(Priority::LOWEST)
        .handle(|plugin, ctx, event| plugin.players.comes_back(ctx, event))?;
    load.on::<PlayerRespawn>()
        .priority(Priority::LOWEST)
        .handle(|plugin, ctx, event| {
            let to = event.to().world;
            plugin.players.let_go(event.player());
            if event.from() != to {
                plugin.rests.left(event.from());
            }
            // Also into the same world: what had to change while they were dead changes now.
            timed("admin.usage.arrive", || {
                plugin.players.came(ctx, event.player(), World(to));
            });
            Ok(())
        })?;
    let modes = load
        .on::<PlayerGameModeChange>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .nested()
        .handle(|plugin, ctx, event| {
            let modes = (event.from(), event.to());
            timed("admin.usage.mode", || {
                plugin.players.changes_mode(ctx, event.player(), modes);
            });
            Ok(())
        })?;
    wake.add(Need::GameModes, modes);
    let places = load
        .on::<PlayerTeleport>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .nested()
        .handle(|plugin, ctx, event| {
            let (from, to) = (event.from(), event.to());
            plugin.players.leaves_place(ctx, event.player(), &from, &to);
            Ok(())
        })?;
    wake.add(Need::LastPlaces, places);
    load.on::<SpawnChange>()
        .nested()
        .handle(|plugin, _, event| {
            plugin.spawns.moved(event.to());
            Ok(())
        })?;
    Ok(())
}
