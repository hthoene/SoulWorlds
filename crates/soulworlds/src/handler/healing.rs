//! Health that does not come back by itself in peaceful.

use soulkit_server::Wake;
use soulkit_server::sdk::abi::events::regain_reason;
use soulkit_server::sdk::event::{EntityRegainHealth, Event as _};
use soulkit_server::sdk::{Concurrent, Load, Result};
use soulworlds_core::view::{Need, Rule};

use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let handler =
        load.on::<EntityRegainHealth>()
            .ignore_cancelled()
            .handle(|plugin, ctx, event| {
                if event.reason() == regain_reason::REGEN
                    && plugin.has_at(ctx, event.entity(), Rule::NoHealing)
                {
                    event.cancel();
                }
                Ok(())
            })?;
    wake.add(Need::Healing, handler);
    Ok(())
}
