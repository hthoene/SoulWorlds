//! Worlds in which no advancement is earned.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{Event as _, PlayerAdvancementCriterion};
use soulkit_server::sdk::{Concurrent, Load, Result};
use soulworlds_core::view::{Need, Rule};

use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let handler = load
        .on::<PlayerAdvancementCriterion>()
        .ignore_cancelled()
        .handle(|plugin, ctx, event| {
            if plugin.has_at(ctx, event.player(), Rule::NoAdvancements) {
                event.cancel();
            }
            Ok(())
        })?;
    wake.add(Need::Advancements, handler);
    Ok(())
}
