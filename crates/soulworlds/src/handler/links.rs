//! Nether and End portals of linked worlds.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{EntityPortal, EntityPortalExit, PlayerChangeWorld};
use soulkit_server::sdk::{Concurrent, Ctx, Load, Priority, Result, Uuid, World};
use soulworlds_core::view::Need;

use crate::plugin::SoulWorlds;
use crate::usage::timed;

/// Without the part `netherportals` they never wake.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    // Early, so that others see where it goes and can still send them elsewhere.
    let portals = load
        .on::<EntityPortal>()
        .priority(Priority::LOW)
        .ignore_cancelled()
        .handle(|plugin, ctx, event| {
            timed("admin.usage.portal", || {
                plugin.journeys.through_portal(ctx, event);
            });
            Ok(())
        })?;
    wake.add(Need::Links, portals);
    let things = load.on::<EntityPortalExit>().handle(|plugin, ctx, event| {
        plugin
            .journeys
            .comes_out(ctx, event.entity(), World(event.to().world));
        Ok(())
    })?;
    wake.add(Need::Links, things);
    let players = load
        .on::<PlayerChangeWorld>()
        .priority(Priority::LOWEST)
        .nested()
        .handle(|plugin, ctx, event| {
            player_comes(plugin, ctx, event.player());
            Ok(())
        })?;
    wake.add(Need::Links, players);
    Ok(())
}

fn player_comes(plugin: &SoulWorlds, ctx: &Ctx<'_>, player: Uuid) {
    if let Ok(at) = ctx.entity(player).location() {
        plugin.journeys.comes_out(ctx, player, World(at.world));
    }
}
