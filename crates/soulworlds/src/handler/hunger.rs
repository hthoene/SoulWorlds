//! Players who do not get hungry.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{Event as _, PlayerFoodLevelChange};
use soulkit_server::sdk::{Concurrent, Load, Result};
use soulworlds_core::view::{Need, Rule};

use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let handler = load
        .on::<PlayerFoodLevelChange>()
        .ignore_cancelled()
        .handle(|plugin, ctx, event| {
            if plugin.has_at(ctx, event.player(), Rule::NoHunger)
            // Eating still helps.
            && i64::from(event.food_level()) < ctx.player(event.player()).food()?
            {
                event.cancel();
            }
            Ok(())
        })?;
    wake.add(Need::Hunger, handler);
    Ok(())
}
