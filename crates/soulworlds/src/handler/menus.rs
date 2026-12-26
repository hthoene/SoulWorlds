//! Clicks in the menu of somebody's inventory. Nobody else's menus are touched.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{InventoryClick, InventoryClose, InventoryDrag};
use soulkit_server::sdk::{Concurrent, Load, Priority, Result};
use soulworlds_core::view::Need;

use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, _: &mut Wake<Need>) -> Result<()> {
    // Early, so that nobody else moves what only is shown.
    load.on::<InventoryClick>()
        .priority(Priority::LOWEST)
        .handle(|plugin, ctx, event| {
            plugin.players.clicks(ctx, event);
            Ok(())
        })?;
    load.on::<InventoryDrag>()
        .priority(Priority::LOWEST)
        .handle(|plugin, _, event| {
            plugin.players.drags(event);
            Ok(())
        })?;
    load.on::<InventoryClose>()
        .nested()
        .handle(|plugin, _, event| {
            plugin.players.closes(event.player());
            Ok(())
        })?;
    Ok(())
}
