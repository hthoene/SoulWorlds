//! The rules of the game, such as `keep_inventory`, also by the names they had before.

use soulkit::message::Message;

/// A rule the server knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameRule {
    /// Its name, without `minecraft:`.
    pub name: Box<str>,
    /// What it is in a new world.
    pub default: Box<str>,
    /// The lowest and the highest number; `None`: it is `true` or `false`.
    pub range: Option<(i64, i64)>,
}

/// Names that have become others than their words with `_` between them. With `!` the rule says the
/// opposite now.
const RENAMED: &[(&str, &str)] = &[
    ("announceAdvancements", "show_advancement_messages"),
    ("commandBlocksEnabled", "command_blocks_work"),
    ("commandModificationBlockLimit", "max_block_modifications"),
    ("disableElytraMovementCheck", "!elytra_movement_check"),
    ("disablePlayerMovementCheck", "!player_movement_check"),
    ("disableRaids", "!raids"),
    ("doDaylightCycle", "advance_time"),
    ("doEntityDrops", "entity_drops"),
    ("doImmediateRespawn", "immediate_respawn"),
    ("doInsomnia", "spawn_phantoms"),
    ("doLimitedCrafting", "limited_crafting"),
    ("doMobLoot", "mob_drops"),
    ("doMobSpawning", "spawn_mobs"),
    ("doPatrolSpawning", "spawn_patrols"),
    ("doTileDrops", "block_drops"),
    ("doTraderSpawning", "spawn_wandering_traders"),
    ("doVinesSpread", "spread_vines"),
    ("doWardenSpawning", "spawn_wardens"),
    ("doWeatherCycle", "advance_weather"),
    ("maxCommandChainLength", "max_command_sequence_length"),
    ("maxCommandForkCount", "max_command_forks"),
    ("minecartMaxSpeed", "max_minecart_speed"),
    ("naturalRegeneration", "natural_health_regeneration"),
    ("snowAccumulationHeight", "max_snow_accumulation_height"),
    ("spawnRadius", "respawn_radius"),
    ("spawnerBlocksEnabled", "spawner_blocks_work"),
];

/// The rule somebody means, and whether they have typed a name that says the opposite.
pub fn find<'a>(rules: &'a [GameRule], typed: &str) -> Option<(&'a GameRule, bool)> {
    let typed = typed.strip_prefix("minecraft:").unwrap_or(typed);
    let known = |name: &str| {
        let mut rules = rules.iter();
        rules.find(|rule| rule.name.eq_ignore_ascii_case(name))
    };
    if let Some(rule) = known(typed) {
        return Some((rule, false));
    }
    let mut renamed = RENAMED.iter();
    let renamed = renamed.find(|(old, _)| old.eq_ignore_ascii_case(typed));
    if let Some((_, new)) = renamed {
        let name = new.strip_prefix('!');
        return Some((known(name.unwrap_or(new))?, name.is_some()));
    }
    // Old names are compared as they were typed or all in small letters.
    let mut rules = rules.iter();
    let joined = |rule: &&GameRule| rule.name.replace('_', "").eq_ignore_ascii_case(typed);
    rules.find(joined).map(|rule| (rule, false))
}

impl GameRule {
    /// The value for the server, or what it must be. `is_opposite` is that of [`find`].
    pub fn read(&self, text: &str, is_opposite: bool) -> Result<String, Message> {
        let Some((least, most)) = self.range else {
            let is_on = match text.to_ascii_lowercase().as_str() {
                "true" | "yes" | "on" => true,
                "false" | "no" | "off" => false,
                _ => return Err(Message::new("rule.game.not-a-switch").arg(&*self.name)),
            };
            return Ok((is_on != is_opposite).to_string());
        };
        let number = text.parse::<i64>().ok();
        let number = number.filter(|number| (least..=most).contains(number));
        number.map(|number| number.to_string()).ok_or_else(|| {
            Message::new("rule.game.not-a-number")
                .arg(&*self.name)
                .arg(least.to_string())
                .arg(most.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(name: &str, range: Option<(i64, i64)>) -> GameRule {
        GameRule {
            name: name.into(),
            default: "".into(),
            range,
        }
    }

    #[test]
    fn old_names_are_understood_also_where_they_say_the_opposite() {
        let rules = [
            rule("keep_inventory", None),
            rule("raids", None),
            rule("advance_time", None),
            rule("random_tick_speed", Some((0, 100))),
        ];
        let found = |typed| find(&rules, typed).map(|(rule, opposite)| (&*rule.name, opposite));
        for typed in [
            "keep_inventory",
            "minecraft:keep_inventory",
            "keepInventory",
            "KEEPINVENTORY",
        ] {
            assert_eq!(found(typed), Some(("keep_inventory", false)), "{typed}");
        }
        assert_eq!(found("doDaylightCycle"), Some(("advance_time", false)));
        assert_eq!(found("disableRaids"), Some(("raids", true)));
        assert_eq!((found("moon"), found("doMobLoot")), (None, None));

        assert_eq!(rules[1].read("true", true).as_deref(), Ok("false"));
        assert_eq!(rules[0].read("on", false).as_deref(), Ok("true"));
        assert_eq!(rules[3].read("007", false).as_deref(), Ok("7"));
        for (at, wrong) in [(0, "1"), (3, "true"), (3, "101"), (3, "")] {
            assert!(rules[at].read(wrong, false).is_err(), "{wrong}");
        }
    }
}
