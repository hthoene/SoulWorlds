//! Worlds without rain and thunder.

use soulkit_server::Wake;
use soulkit_server::sdk::abi::worlds::weather;
use soulkit_server::sdk::event::{Event as _, WeatherChange};
use soulkit_server::sdk::{Concurrent, Load, Result};
use soulworlds_core::view::{Need, Rule};

use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let handler = load
        .on::<WeatherChange>()
        .ignore_cancelled()
        // Also hears of the clear sky a world gets from us when it opens.
        .nested()
        .handle(|plugin, _, event| {
            if event.to() != weather::CLEAR && plugin.has(event.world(), Rule::NoWeather) {
                event.cancel();
            }
            Ok(())
        })?;
    wake.add(Need::Weather, handler);
    Ok(())
}
