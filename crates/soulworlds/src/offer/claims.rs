//! Worlds other plugins look after themselves. They stay theirs until the server stops, so that
//! nobody else takes them while a plugin is loaded anew.

use std::sync::Arc;

use soulkit_server::api::{Extensions, Gate, News};
use soulkit_server::sdk::{Concurrent, Load, Result, info};
use soulworlds_api::{ADDS_VERSION, Adds};
use soulworlds_core::outside::Claim;

use crate::plugin::SoulWorlds;
use crate::worlds::Worlds;

/// Hears from now on which plugins claim worlds. Belongs into `load`.
pub(super) fn listen(
    load: &mut Load<SoulWorlds, Concurrent>,
    worlds: &Worlds,
    gate: &Gate,
) -> Result<Extensions<Adds>> {
    let worlds = worlds.clone();
    let claims = Extensions::new(
        "soulworlds",
        ADDS_VERSION,
        gate,
        move |_, news: News<Adds>| {
            let News::Came { plugin, adds, .. } = news else {
                return;
            };
            let claims = adds.worlds.into_iter().map(|claim| Claim {
                plugin: Arc::clone(&plugin),
                worlds: claim.worlds.into(),
                group: claim.group.map(Into::into),
            });
            let claims: Vec<_> = claims.collect();
            let names: Vec<_> = claims.iter().map(|claim| &*claim.worlds).collect();
            let is_new = worlds.view().claims.differ(&plugin, &claims);
            if is_new {
                info!(
                    "{plugin} looks after these worlds itself: {}",
                    names.join(", ")
                );
                worlds.change(|view| view.claims.set(&plugin, claims));
            }
        },
    );
    claims.listen(load)?;
    Ok(claims)
}
