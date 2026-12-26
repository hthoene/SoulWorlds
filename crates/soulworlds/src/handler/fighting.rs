//! Players who cannot hurt each other. What a plugin with places refuses stays refused.

use soulkit_server::Wake;
use soulkit_server::sdk::event::{EntityDamage, Event as _};
use soulkit_server::sdk::{Concurrent, Load, Player, Result, Uuid};
use soulworlds_core::view::{Need, Rule};

use crate::plugin::SoulWorlds;

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let handler = load
        .on::<EntityDamage>()
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            let (victim, attacker) = (event.entity(), event.attacker());
            let is_other = !attacker.is_nil() && attacker.to_u128() != victim.to_u128();
            if is_other
                && plugin.has(event.world(), Rule::NoFighting)
                && is_player(victim)
                && is_player(attacker)
            {
                event.cancel();
            }
            Ok(())
        })?;
    wake.add(Need::Fighting, handler);
    Ok(())
}

fn is_player(being: Uuid) -> bool {
    Player::new(being).info().is_ok()
}
