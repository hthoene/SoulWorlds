//! `/worlds regen`: makes a world anew.

use soulkit::arguments;
use soulkit::command::{LongEither, LongSwitch, Required};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::work::{NewSeed, Regenerate, Resets, Unload};

use super::{Sure, lasting};
use crate::kind::{KnownWorld, world_of};
use crate::world::{new::Seed, people};
use crate::{Command, SoulWorlds, WORLDS, inventory};

arguments! {
    struct Input for SoulWorlds {
        world: Key = Required(KnownWorld),
        seed: Option<Option<i64>> = LongEither("seed", Some('s'), Seed),
        config: bool = LongSwitch("reset-world-config", None),
        rules: bool = LongSwitch("reset-gamerules", None),
        border: bool = LongSwitch("reset-world-border", None),
        remove_players: bool = LongSwitch("remove-players", Some('r')),
    }
}

pub const COMMAND: Command = Command::new(&["regen"], "soulworlds.core.regen", |given, call| {
    let given = Input::read(given)?;
    let world = world_of(call, Some(given.world))?;
    let name = &world.entry.name;
    let resets = Resets {
        config: given.config,
        rules: given.rules,
        border: given.border,
    };
    let seed = match given.seed {
        None => NewSeed::Same,
        Some(None) => NewSeed::Of(call.own().server.draw_seed()),
        Some(Some(seed)) => NewSeed::Of(seed),
    };
    let unload = Unload::new(world.entry.key.clone(), name, people(given.remove_players));
    let why = lasting(call, "kept.regen.sure", "kept.regen.sure-now").arg(&**name);
    let begun = Message::new("kept.regen.begun").arg(&**name);
    let begun = match inventory::stays(&call.own().view, &world) {
        Some(stays) => Message::join([begun, Message::text(" "), stays]),
        None => begun,
    };
    let sure = Sure {
        why,
        begun,
        operation: Regenerate::new(unload, seed, resets),
        sends_away: given.remove_players,
        world,
    };
    sure.ask(call, given.seed)
})
.within(&WORLDS)
.text("kept.regen")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};
    use soulworlds_core::work::People;

    use super::*;
    use crate::COMMANDS;
    use crate::testing::{SEED, Town, english};

    #[test]
    fn it_asks_and_hands_over_what_was_typed() {
        let town = Town::new("regen", &["Arena"]);
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let unload = |people| Unload::new(Key::parse("arena").unwrap(), "Arena", people);
        let all = Resets {
            config: true,
            rules: true,
            border: true,
        };
        let resets = "--reset-world-config --reset-gamerules --reset-world-border";
        for (line, expected) in [
            ("", Regenerate::new(unload(People::Stay), NewSeed::Same, Resets::default())),
            ("--seed", Regenerate::new(unload(People::Stay), NewSeed::Of(SEED), Resets::default())),
            ("--seed 5 -r", Regenerate::new(unload(People::Leave), NewSeed::Of(5), Resets::default())),
            (resets, Regenerate::new(unload(People::Stay), NewSeed::Same, all)),
        ] {
            let asked = typed(&format!("/worlds regen arena {line}"));
            assert!(asked[0].starts_with("Make Arena anew? "), "{asked:?}");
            assert_eq!(town.asked(), Vec::<String>::new());
            assert_eq!(typed("/worlds confirm 123"), ["Arena is being made anew."]);
            assert_eq!(town.asked(), [format!("{expected:?}")]);
        }
    }
}
