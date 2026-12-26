//! The placeholders `%soulworlds_…%`. They answer from any thread, from what is known already.

use soulkit_server::sdk::abi::worlds::weather;
use soulkit_server::sdk::services::{self, ServicePriority};
use soulkit_server::sdk::{Player, Result, Uuid};
use soulworlds_core::name::Key;
use soulworlds_core::outside::{Around, Asked, Placeholder};

use crate::opened::{About, find};
use crate::server::key_of;
use crate::worlds::Worlds;

/// Our own prefix, and those of the plugin whose names these are. If another plugin offers one of
/// the latter, it goes first.
const NAMESPACES: [(&str, ServicePriority); 3] = [
    ("soulworlds", ServicePriority::Normal),
    ("multiverse-core", ServicePriority::Lowest),
    ("multiverse-inventories", ServicePriority::Lowest),
];

/// Belongs into `load`.
pub(super) fn register(worlds: &Worlds) -> Result<()> {
    for (namespace, priority) in NAMESPACES {
        let worlds = worlds.clone();
        let answer = move |player: Option<Uuid>, text: &str| {
            let view = worlds.view();
            if !view.settings.api.placeholders {
                return None;
            }
            let at = player.and_then(|player| Player::new(player).position().ok());
            let world = at.and_then(|at| key_of(&view, at.world));
            let asked = Asked {
                view: &view,
                world: world.as_ref(),
                around: &Here,
            };
            Placeholder::read(text, &asked)
        };
        services::register_placeholders(namespace, priority, answer)?;
    }
    Ok(())
}

/// The server.
struct Here;

impl Around for Here {
    fn is_loaded(&self, world: &Key) -> bool {
        let there = find(world).ok().flatten();
        there.is_some_and(|there| About::of(there).is_ok_and(|about| about.is_loaded))
    }

    fn people(&self, world: &Key) -> Vec<String> {
        let Some(there) = find(world).ok().flatten() else {
            return Vec::new();
        };
        let all = Player::positions().unwrap_or_default().into_iter();
        let inside = all.filter(|at| at.world == there.0);
        // Whoever has just left has no name.
        inside
            .filter_map(|at| Player::new(at.player).name().ok())
            .collect()
    }

    fn time(&self, world: &Key) -> Option<i64> {
        find(world).ok()??.time().ok()
    }

    fn weather(&self, world: &Key) -> Option<&'static str> {
        match find(world).ok()??.weather().ok()?.weather {
            weather::CLEAR => Some("clear"),
            weather::RAIN => Some("rain"),
            weather::THUNDER => Some("thunder"),
            _ => None,
        }
    }
}
