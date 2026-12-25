//! The rules of the game this server knows.

use std::sync::{Arc, OnceLock};

use serde_json::Value;
use soulkit_server::sdk::{registry_entries, registry_entry};
use soulworlds_core::rule::game::GameRule;

const REGISTRY: &str = "minecraft:game_rule";

/// All of them by name. They do not change while the server runs.
pub fn all() -> Arc<[GameRule]> {
    static RULES: OnceLock<Arc<[GameRule]>> = OnceLock::new();
    Arc::clone(RULES.get_or_init(|| {
        let names = registry_entries(REGISTRY).unwrap_or_default();
        let mut rules: Vec<_> = names.iter().filter_map(|name| read(name)).collect();
        rules.sort_by(|one, other| one.name.cmp(&other.name));
        rules.into()
    }))
}

fn read(name: &str) -> Option<GameRule> {
    let about = registry_entry(REGISTRY, name).ok()?;
    let about: Value = serde_json::from_str(&about).ok()?;
    let number = |key: &str| about.get(key).and_then(Value::as_i64);
    let is_number = about.get("type").and_then(Value::as_str) == Some("int");
    Some(GameRule {
        name: name.strip_prefix("minecraft:").unwrap_or(name).into(),
        default: about.get("default")?.to_string().into(),
        range: is_number.then(|| {
            let least = number("min").unwrap_or(i32::MIN.into());
            (least, number("max").unwrap_or(i32::MAX.into()))
        }),
    })
}
