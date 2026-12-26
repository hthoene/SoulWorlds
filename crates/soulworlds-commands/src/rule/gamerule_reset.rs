//! `/worlds gamerule reset`: a rule of the game as in a new world.

use soulkit::arguments;
use soulkit::command::{Optional, Required};
use soulworlds_core::name::Key;
use soulworlds_core::rule::game::GameRule;

use super::gamerule_set::{NODE, set};
use super::kinds::OneRule;
use crate::kind::SomeWorlds;
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        rule: (GameRule, bool) = Required(OneRule),
        worlds: Option<Vec<Key>> = Optional(SomeWorlds),
    }
}

pub const COMMAND: Command = Command::new(&["gamerule reset"], NODE, |given, call| {
    let Input {
        rule: (rule, _),
        worlds,
    } = Input::read(given)?;
    set(call, &rule, &rule.default, worlds)
})
.within(&WORLDS)
.text("rule.gamerule-reset")
.takes(Input::PARAMS);
