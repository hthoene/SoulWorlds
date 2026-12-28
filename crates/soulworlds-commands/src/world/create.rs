//! `/worlds create`: makes a new world.

use soulkit::arguments;
use soulkit::command::{LongSetting, LongSwitch, Required};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::work::{Create, Spawn};
use soulworlds_core::world::property::{Properties, Property};
use soulworlds_core::world::{Entry, Environment};

use super::generator::{Biome, Generator, Settings, WORLD_TYPE, with_settings};
use super::new::{Begin, ENVIRONMENT, NewName, Seed, Values};
use crate::seen::asker;
use crate::{Command, SoulWorlds, WORLDS, inventory, look};

arguments! {
    struct Input for SoulWorlds {
        name: (Box<str>, Key) = Required(NewName),
        environment: Environment = Required(ENVIRONMENT),
        seed: Option<i64> = LongSetting("seed", None, Seed),
        generator: Option<Box<str>> = LongSetting("generator", None, Generator),
        world_type: Option<&'static str> = LongSetting("world-type", None, WORLD_TYPE),
        generator_settings: Option<serde_json::Map<String, serde_json::Value>> =
            LongSetting("generator-settings", None, Settings),
        biome: Option<Box<str>> = LongSetting("biome", None, Biome),
        no_structures: bool = LongSwitch("no-structures", None),
        no_adjust_spawn: bool = LongSwitch("no-adjust-spawn", None),
        spawn: Option<Spawn> = LongSetting("force-spawn-position", Some('f'), Begin),
        bonus_chest: bool = LongSwitch("generate-bonus-chest", Some('c')),
        properties: Option<Vec<(&'static Property<Properties>, String)>> =
            LongSetting("properties", None, Values),
    }
}

pub const COMMAND: Command = Command::new(&["create"], "soulworlds.core.create", |given, call| {
    let given = Input::read(given)?;
    let (name, key) = given.name;
    if given.world_type.is_some() && given.generator.is_some() {
        return Err(Message::new("world.create.two-terrains").into());
    }
    if given.world_type.is_some() && given.environment != Environment::Normal {
        return Err(Message::new("world.create.only-normal").into());
    }
    if given.bonus_chest && given.spawn.is_some() {
        return Err(Message::new("world.create.no-chest-there").into());
    }
    let naming = look::naming(&call.own().view, &key);
    let own = inventory::of_its_own(&call.own().view, &name, &key);
    let mut entry = Entry::new(&*name, key, given.environment);
    entry.seed = given.seed;
    let terrain = given.generator.or_else(|| given.world_type.map(Into::into));
    (entry.generator, entry.generator_settings) =
        with_settings(terrain.unwrap_or_default(), given.generator_settings, given.biome.as_deref())?;
    entry.has_structures = !given.no_structures;
    for (property, value) in given.properties.unwrap_or_default() {
        property.set(&mut entry.properties, &value)?;
    }
    if given.no_adjust_spawn {
        entry.properties.respawn.adjust_spawn = false;
    }
    let create = Create::new(entry, call.own().server.draw_seed()).spawn(given.spawn);
    let create = create.bonus_chest(given.bonus_chest);
    call.own().work(Box::new(create), asker(call.caller()))?;
    let begun = Message::new("world.create.begun").arg(&*name);
    let lines = std::iter::once(begun).chain(naming).chain(own);
    Ok(lines.collect::<Vec<_>>().into())
})
.within(&WORLDS)
.text("world.create")
.takes(Input::PARAMS);

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, complete_line, type_line};
    use soulworlds_core::name::new_world;

    use super::*;
    use crate::COMMANDS;
    use crate::testing::{SEED, Town, english};

    #[test]
    fn it_hands_over_a_world_as_typed() {
        let town = Town::new("create", &["lobby"]);
        let anna = Somebody::player(town.seen());
        let typed = |line: &str| type_line(COMMANDS, line, &anna, &english()).lines;
        let told = typed("/worlds create Arena normal");
        assert_eq!(told[0], "Arena is being made.");
        assert!(told[1].ends_with(": /worlds inventories add-worlds default arena"), "{told:?}");
        let (name, key) = new_world("Arena").unwrap();
        let plain = Entry::new(name, key, Environment::Normal);
        assert_eq!(town.asked(), [format!("{:?}", Create::new(plain, SEED))]);

        let line = "/worlds create sky:deep the_end --seed x --generator void --no-structures \
            --no-adjust-spawn -f 1,70,2:30:90 --properties pvp=no,world-blacklist=lobby,mine,scale=3";
        assert_eq!(typed(line)[0], "sky_deep is being made.");
        let (name, key) = new_world("sky:deep").unwrap();
        let mut entry = Entry::new(name, key, Environment::End);
        entry.seed = Some(120);
        entry.generator = "void".into();
        entry.has_structures = false;
        entry.properties.respawn.adjust_spawn = false;
        entry.properties.play.pvp = false;
        entry.properties.access.world_blacklist = ["lobby".into(), "mine".into()].into();
        let scale = soulworlds_core::world::property::find("scale").unwrap();
        scale.set(&mut entry.properties, "3").unwrap();
        let spawn = Spawn {
            at: [1.0, 70.0, 2.0],
            pitch: 30.0,
            yaw: 90.0,
        };
        let create = Create::new(entry, SEED).spawn(Some(spawn));
        assert_eq!(town.asked(), [format!("{create:?}")]);
    }

    #[test]
    fn flat_worlds_have_layers_and_whole_worlds_one_biome() {
        let town = Town::new("create-ground", &["lobby"]);
        let anna = Somebody::player(town.seen());
        let usual = r#"[{"block":"bedrock","height":1},{"block":"dirt","height":2},{"block":"grass_block","height":1}]"#;
        let flat = format!(r#"{{"biome":"desert","layers":{usual}}}"#);
        for (typed, generator, settings) in [
            ("--biome @single:minecraft:desert", "single_biome_surface", r#"{"biome":"minecraft:desert"}"#),
            ("--world-type flat --biome @single:Desert", "flat", &flat),
            (
                r#"--generator flat --generator-settings {"layers":[{"block":"stone","height":3}]}"#,
                "flat",
                r#"{"layers":[{"block":"stone","height":3}]}"#,
            ),
            (r#"--world-type flat --generator-settings '{ "lakes": true, "layers": [] }'"#, "flat", r#"{"lakes":true,"layers":[]}"#),
        ] {
            let told = type_line(COMMANDS, &format!("/worlds create a normal -c {typed}"), &anna, &english()).lines;
            assert_eq!(told[0], "a is being made.", "{typed}");
            let (name, key) = new_world("a").unwrap();
            let mut entry = Entry::new(name, key, Environment::Normal);
            (entry.generator, entry.generator_settings) = (generator.into(), settings.into());
            assert_eq!(town.asked(), [format!("{:?}", Create::new(entry, SEED).bonus_chest(true))]);
        }
    }

    #[test]
    fn mistakes_hand_nothing_over() {
        let town = Town::new("create-wrong", &["lobby"]);
        let anna = Somebody::player(town.seen());
        for (line, why) in [
            ("Lobby normal", "There is a world lobby already."),
            ("a moon", "Choose one of: normal, nether, the_end."),
            ("\"a b\" normal", "The name of a world has no spaces."),
            ("a nether --world-type flat", "`--world-type` is only for normal worlds."),
            ("a normal --world-type flat --generator void", "Type either"),
            ("a normal --generator plugin:", "There is no generator plugin:."),
            ("a normal --properties pvp=maybe", "Must be true or false."),
            ("a normal --properties moon=1", "There is no property moon."),
            ("a normal --properties pvp", "Type a property"),
            ("a normal -f 1,2", "Must be"),
            ("a normal --generator-settings {}", "`--generator-settings` is only for flat worlds"),
            ("a normal --world-type flat --generator-settings [1]", "Must be a JSON object"),
            ("a normal --biome desert", "Must be `@single:"),
            ("a normal --generator void --biome @single:desert", "A single biome is"),
            (
                r#"a normal --world-type flat --biome @single:desert --generator-settings {"biome":"plains"}"#,
                "Two biomes",
            ),
            ("a normal -c -f 1,70,2", "The bonus chest"),
        ] {
            let line = format!("/worlds create {line}");
            let told = type_line(COMMANDS, &line, &anna, &english()).lines;
            let plain = |text: &str| text.replace('`', "");
            assert!(plain(&told[0]).starts_with(&plain(why)), "{line} {told:?}");
        }
        assert_eq!(town.asked(), Vec::<String>::new());
    }

    #[test]
    fn properties_are_completed_piece_by_piece() {
        let town = Town::new("create-suggest", &["lobby"]);
        let anna = Somebody::player(town.seen());
        let offered = |line: &str| {
            let line = format!("/worlds create a normal {line}");
            let ends = complete_line(COMMANDS, &line, &anna).into_iter();
            let ends = ends.map(|own| own.rsplit(' ').next().unwrap_or_default().to_owned());
            ends.collect::<Vec<_>>()
        };
        assert_eq!(offered("--properties hung"), ["hunger="]);
        assert_eq!(offered("--properties hunger=f"), ["hunger=false"]);
        assert_eq!(offered("--properties pvp=true,hung"), ["pvp=true,hunger="]);
        assert_eq!(offered("--generator v"), ["void"]);
    }
}
