//! Who may come into a world, also when somebody else sends them.

use soulkit_server::Wake;
use soulkit_server::sdk::event::PlayerTeleport;
use soulkit_server::sdk::{Concurrent, Load, Priority, Result};
use soulworlds_core::view::Need;

use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    // Late, so that a place that another plugin has changed counts.
    let teleports = load
        .on::<PlayerTeleport>()
        .priority(Priority::HIGHEST)
        .ignore_cancelled()
        .nested()
        .handle(|plugin, ctx, event| {
            plugin.journeys.sent_by_others(ctx, event);
            Ok(())
        })?;
    wake.add(Need::Teleports, teleports);
    Ok(())
}
