//! `/worlds gamerule set`: changes a rule of the game in one world or several.

use soulkit::arguments;
use soulkit::command::run::Answer;
use soulkit::command::{Call, Optional, Required};
use soulkit::message::{Message, Tone};
use soulworlds_core::name::Key;
use soulworlds_core::rule::game::GameRule;

use super::kinds::{OneRule, RuleValue};
use crate::admin::question;
use crate::kind::{SomeWorlds, open_world_of};
use crate::{Command, SoulWorlds, WORLDS, look};

/// Who may change them.
pub const NODE: &str = "soulworlds.core.gamerule.set";

arguments! {
    struct Input for SoulWorlds {
        rule: (GameRule, bool) = Required(OneRule),
        value: String = Required(RuleValue),
        worlds: Option<Vec<Key>> = Optional(SomeWorlds),
    }
}

pub const COMMAND: Command = Command::new(&["gamerule set"], NODE, |given, call| {
    let Input {
        rule: (rule, is_opposite),
        value,
        worlds,
    } = Input::read(given)?;
    let value = rule.read(&value, is_opposite)?;
    set(call, &rule, &value, worlds)
})
.within(&WORLDS)
.text("rule.gamerule-set")
.takes(Input::PARAMS);

/// Sets a rule in these worlds, or in that of the sender.
pub fn set(
    call: &Call<'_, SoulWorlds>,
    rule: &GameRule,
    value: &str,
    worlds: Option<Vec<Key>>,
) -> Answer<SoulWorlds> {
    let named = worlds.map_or(vec![None], |worlds| worlds.into_iter().map(Some).collect());
    // Nothing is changed as long as one of them is wrong.
    let worlds = named.into_iter().map(|world| open_world_of(call, world));
    let keys: Vec<Key> = worlds
        .map(|world| world.map(|world| world.entry.key.clone()))
        .collect::<Result<_, _>>()?;
    let view = &call.own().view;
    if view.shares_values {
        let why = Message::new("rule.game.everywhere").arg(super::shared());
        call.confirm(question(&view.settings, why, (&rule.name, value)))?;
    }
    for key in &keys {
        call.own().server.set_game_rule(key, rule, value)?;
    }
    let names = keys.iter().map(|key| look::name(view, key));
    Ok(Message::new("rule.game.done")
        .arg(&*rule.name)
        .arg(names.collect::<Vec<_>>().join(", "))
        .arg(Message::text(value).tone(Tone::Value))
        .into())
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn rules_are_set_in_several_worlds() {
        let town = Town::new("gamerule", &["Arena", "lobby", "mine"]);
        town.open("arena", 1);
        town.open("lobby", 2);
        let typed = |line: &str| {
            let console = Somebody::console(town.seen());
            let line = format!("/worlds gamerule {line}");
            type_line(COMMANDS, &line, &console, &english()).lines
        };
        let done = ["keep_inventory in Arena, lobby is now true."];
        assert_eq!(typed("set keepInventory true arena,lobby"), done);
        assert_eq!(typed("set disableRaids true *"), ["raids in Arena, lobby is now false."]);
        assert_eq!(typed("set random_tick_speed 9 arena"), ["random_tick_speed in Arena is now 9."]);
        let told = typed("list arena");
        assert_eq!(told, ["Game rules in Arena", "keep_inventory: true", "raids: false", "random_tick_speed: 9"]);
        assert_eq!(typed("reset random_tick_speed arena"), ["random_tick_speed in Arena is now 3."]);
        assert_eq!(typed("set raids true arena,mine"), ["mine is not loaded."]);
        assert_eq!(typed("list arena --filter raids")[1], "raids: false");
        assert_eq!(typed("set moon true arena")[0], "There is no game rule moon.");
        assert_eq!(typed("set raids 3 arena"), ["raids must be true or false."]);

        let anna = Somebody::player(town.seen());
        let offered = complete_line(COMMANDS, "/worlds gamerule set raids true arena,l", &anna);
        assert_eq!(offered, ["/worlds gamerule set raids true arena,lobby"]);
    }

    #[test]
    fn it_asks_where_worlds_share_their_rules() {
        let town = Town::new("gamerule-shared", &["Arena"]);
        town.open("arena", 1);
        town.share_values();
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let asked = typed("/worlds gamerule set raids false arena");
        assert!(asked[0].contains("in all worlds") && asked[0].contains("separate-values"), "{asked:?}");
        assert_eq!(town.rule("arena", "raids"), None);
        assert_eq!(typed("/worlds confirm 123"), ["raids in Arena is now false."]);
        assert!(typed("/worlds info arena")[1].contains("separate-values"));
    }
}
