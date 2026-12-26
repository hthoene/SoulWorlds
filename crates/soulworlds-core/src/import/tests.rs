//! Files made up as the public documentation of the original describes them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soulkit::testing::folder;

use super::*;
use crate::group::{Group, Share, Shares};
use crate::link::Portal as Gate;
use crate::name::Key;
use crate::named::Named as _;
use crate::settings::Settings;
use crate::view::View;
use crate::work::Facts;
use crate::world::property::{Beings, Difficulty, GameMode, Rate};
use crate::world::{Entry, Environment, Identity};

const WORLDS: &str = "\
minecraft:overworld:
  alias: ''
  read-only: {environment: normal, legacy-world-name: world, seed: 1}
minecraft:arena:
  alias: '&aArena'
  pvp: false
  gamemode: adventure
  difficulty: hard
  scale: 1.0
  biome: plains
  shiny: true
  player-limit: many
  respawn-world: world
  world-blacklist: [gone]
  entry-fee: {enabled: true, amount: 3.0, currency: DIAMOND}
  meta: {colour: red}
  spawn-location: {==: MVSpawnLocation, x: 1.5, y: 64.0, z: -2.5, pitch: 10.0, yaw: 90.0}
  spawning:
    monster: {spawn: false, tick-rate: 9, spawn-limit: '@unset', exceptions: [zombie]}
    dragons: {spawn: false}
  read-only: {environment: nether, generator-settings: '', legacy-world-name: Arena, seed: 5}
  version: 1.3
minecraft:lost:
  read-only: {environment: normal, legacy-world-name: lost, seed: 5}
sky:islands:
  generator: VoidGen:high
  read-only: {environment: normal, generator-settings: '', legacy-world-name: sky_islands, seed: 5}
nonsense: 5
";
const PORTALS: &str = "\
portals:
  Exit:
    action: {type: multiverse-destination, value: 'p:cmd'}
    entry-fee: {currency: diamond, price: 2.0}
    location: Arena:2.0,64.0,2.0:-3.0,66.0,3.0
    message: {action-success: '&aHi', no-permission: '@default'}
    owner: Anna
    safe-teleport: false
    version: 1.3
  cmd:
    action: {type: command, value: 'op:mvtp %player% world'}
    entry-fee: {currency: air, price: 0.0}
    location: world:0.0,64.0,0.0:0.0,64.0,0.0
  near:
    action: {type: command, value: 'op:setblock ~ ~ ~ stone'}
    location: world:0.0,64.0,0.0:0.0,64.0,0.0
  away:
    location: gone:0.0,64.0,0.0:0.0,64.0,0.0
";
const GROUPS: &str = "\
groups:
  default:
    worlds: [world, world_nether, world_the_end]
    shares: [all]
  arenas:
    worlds: [Arena, 'r=(']
    shares: [inventory, economy]
";

/// The files of a small server.
pub(crate) fn files(name: &str) -> PathBuf {
    let plugins = folder(name);
    for (file, text) in [
        ("Multiverse-Core/worlds.yml", WORLDS),
        (
            "Multiverse-Core/anchors.yml",
            "anchors:\n  hub: arena:8.50,-60.00,8.50:5.00:90.00\n  far: gone:1,2,3:0:0\n  odd: here\n",
        ),
        (
            "Multiverse-Core/config.yml",
            "world: {enforce-access: true, world-name-format: {nether: 'n_%overworld%', end: '%overworld%_the_end'}}\n\
             portal: {use-custom-portal-search: true}\nevent-priority: {player-portal: high}\n\
             misc: {silent-start: true}\nmessaging: {default-locale: de, per-player-locale: true}\nversion: 5.3\n",
        ),
        ("Multiverse-Portals/portals.yml", PORTALS),
        (
            "Multiverse-Portals/config.yml",
            "portal-creation: {wand-material: STICK}\nportal-usage: {use-on-move: true}\nversion: 5.1\n",
        ),
        (
            "Multiverse-NetherPortals/links.yml",
            "arena: {nether: World, end: arena, side: world}\ngone: {nether: world}\nworld: arena\n",
        ),
        ("Multiverse-NetherPortals/config.yml", "bounceback: false\n"),
        ("Multiverse-Inventories/groups.yml", GROUPS),
        (
            "Multiverse-Inventories/config.yml",
            "share-handling:\n  default-ungrouped-worlds: true\n  active-optional-shares: [last_location, recipes]\n\
             sharables: {use-byte-serialization-for-inventory-data: true}\nfirst-run: false\n",
        ),
    ] {
        let path = plugins.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    plugins
}

fn key(name: &str) -> Key {
    Key::parse(name).unwrap()
}

/// The worlds as they lie on the disk: all but one.
pub(crate) fn grounds() -> Grounds {
    let ground = |identity, seed, kind| Ground {
        missing: None,
        facts: Facts {
            identity: Some(Identity(identity)),
            seed: Some(seed),
            kinds: vec![kind],
        },
        is_configured: false,
    };
    let missing = Ground {
        missing: Some(soulkit::message::Message::new("work.folder.missing").arg("lost")),
        ..Ground::default()
    };
    [
        (key("overworld"), ground(1, 1, Environment::Normal)),
        (key("arena"), ground(2, 7, Environment::Normal)),
        (key("lost"), missing),
        (key("sky:islands"), ground(3, 5, Environment::Normal)),
    ]
    .into()
}

pub(crate) fn view() -> View {
    let mut main = Entry::new("world", key("overworld"), Environment::Normal);
    main.identity = Some(Identity(1));
    let mut view = View::new(Arc::default(), vec![main]);
    view.change_groups(|all| all.set(Group::first()));
    view
}

fn open(folder: &Path) -> Old {
    Old::open(folder, "world").unwrap()
}

fn said(lost: &[soulkit::files::Problem]) -> Vec<String> {
    let line = |one: &soulkit::files::Problem| {
        let line = one.line.unwrap_or(0);
        format!("{}:{line}: {}: {:?}", one.file, one.key, one.what)
    };
    lost.iter().map(line).collect()
}

#[test]
fn everything_comes_over_once_and_what_does_not_is_named() {
    let old = open(&files("import-all"));
    let (mut view, mut lost) = (view(), Vec::new());
    let taken = old.fill(&mut view, &grounds(), &mut lost);
    let expected = Taken {
        worlds: 2,
        anchors: 1,
        links: 2,
        portals: 3,
        groups: 2,
    };
    assert_eq!(taken, expected);

    let arena = &view.get(&key("arena")).unwrap().entry;
    assert_eq!((&*arena.name, arena.seed), ("Arena", Some(7)));
    assert_eq!(
        (arena.environment, arena.identity),
        (Environment::Normal, Some(Identity(2)))
    );
    let own = &arena.properties;
    assert!(!own.play.pvp && own.play.gamemode == GameMode::Adventure);
    assert_eq!(own.play.difficulty, Some(Difficulty::Hard));
    assert_eq!(own.travel.scale, None);
    assert!(own.access.entryfee_enabled && own.access.entryfee_amount > 2.0);
    assert_eq!(own.spawning[Beings::Monster].tick_rate, Rate::Number(9));
    assert!(!own.spawning[Beings::Monster].spawn);
    assert_eq!(arena.meta.get("colour"), Some("red"));
    let sky = &view.get(&key("sky:islands")).unwrap().entry;
    assert_eq!(
        (&*sky.name, &*sky.generator),
        ("sky_islands", "bukkit:VoidGen:high")
    );
    assert_eq!(
        view.anchors.find("hub").unwrap().place.at,
        [8.5, -60.0, 8.5]
    );
    let link = view.links.find("arena").unwrap();
    assert_eq!(
        (link.to(Gate::Nether), link.to(Gate::End)),
        (Some("world"), Some("Arena"))
    );
    let exit = view.portals().find("exit").unwrap();
    assert_eq!(
        (exit.name(), &exit.world, exit.area.volume()),
        ("Exit", &key("arena"), 36)
    );
    assert!(!exit.rules.safe_teleport && exit.rules.price > 1.0);
    let command = view.portals().find("cmd").unwrap();
    assert_eq!(&*command.rules.action, "console:mvtp %player% world");
    assert!(command.rules.price <= 0.0);
    let arenas = view.groups().find("arenas").unwrap();
    assert!(arenas.shares == Shares::read(["inventory"]).unwrap() && arenas.worlds.len() == 1);

    let told = said(&lost);
    for part in [
        "worlds.yml:28: nonsense: ",
        "minecraft:arena.read-only.environment: ",
        "minecraft:arena.read-only.seed: ",
        "worlds.yml:10: minecraft:arena.biome: ",
        "worlds.yml:11: minecraft:arena.shiny: ",
        "worlds.yml:12: minecraft:arena.player-limit: ",
        "minecraft:arena.spawning.dragons: ",
        "minecraft:arena.world-blacklist: ",
        "minecraft:lost",
        "sky:islands.generator: ",
        "anchors.yml:3: anchors.far: ",
        "anchors.yml:4: anchors.odd: ",
        "links.yml:1: arena.side: ",
        "links.yml:2: gone.nether: ",
        "links.yml:3: world: ",
        "portals.cmd.action: ",
        "portals.near.action: ",
        "portals.away: ",
        "groups.arenas.worlds: ",
        "groups.arenas.shares: ",
    ] {
        assert!(
            told.iter().any(|line| line.contains(part)),
            "{part}: {told:#?}"
        );
    }
    assert_eq!(told.len(), 20, "{told:#?}");

    // Once more nothing is new, and only what cannot come over is told again.
    let (before, mut again) = (view.clone(), Vec::new());
    assert_eq!(
        old.fill(&mut view, &grounds(), &mut again),
        Taken::default()
    );
    assert_eq!(view.worlds().len(), before.worlds().len());
    assert!(
        said(&again).iter().all(|line| told.contains(line)),
        "{:#?}",
        said(&again)
    );
}

#[test]
fn what_is_set_here_stays_and_is_named() {
    let old = open(&files("import-own"));
    let mut view = view();
    let mut arena = Entry::new("arena", key("arena"), Environment::Normal);
    arena.identity = Some(Identity(2));
    arena.properties.play.gamemode = GameMode::Creative;
    view.put(arena);
    let mut group = Group::new("arenas");
    group.shares = Shares::ALL;
    view.change_groups(|all| all.set(group));
    let mut lost = Vec::new();
    old.fill(&mut view, &grounds(), &mut lost);
    let arena = &view.get(&key("arena")).unwrap().entry;
    assert_eq!(
        (&*arena.name, arena.properties.play.gamemode),
        ("Arena", GameMode::Creative)
    );
    assert!(!arena.properties.play.pvp);
    assert_eq!(view.groups().find("arenas").unwrap().shares, Shares::ALL);
    let told = said(&lost);
    let is_told = |part: &str| {
        told.iter()
            .any(|line| line.contains(part) && line.contains("import.own"))
    };
    assert!(
        is_told("arena.gamemode") && is_told("groups.arenas"),
        "{told:#?}"
    );
}

#[test]
fn settings_come_over_from_every_part() {
    let old = open(&files("import-settings"));
    let mut lost = Vec::new();
    let settings = old.settings(&Settings::default(), &mut lost);
    assert!(
        settings.world.enforce_access && settings.netherportals.portal.use_custom_portal_search
    );
    assert_eq!(settings.messages.default_language, "de");
    assert!(!settings.netherportals.bounceback);
    assert_eq!(
        settings.portals.portal_creation.wand_material,
        "minecraft:stick"
    );
    let sharing = &settings.inventories.share_handling;
    assert!(sharing.default_ungrouped_worlds);
    assert_eq!(sharing.active_optional_shares, [Share::LastLocation]);
    let told = said(&lost);
    let expected = ["world-name-format.nether", "silent-start", "recipes"];
    assert_eq!(told.len(), expected.len(), "{told:#?}");
    for (line, part) in told.iter().zip(expected) {
        assert!(line.contains(part), "{told:#?}");
    }
    assert_eq!(changed(&Settings::default(), &settings).len(), 7);

    let mut own = Settings::default();
    own.portals.portal_creation.wand_material = "minecraft:bone".into();
    let mut lost = Vec::new();
    let settings = old.settings(&own, &mut lost);
    assert_eq!(
        settings.portals.portal_creation.wand_material,
        "minecraft:bone"
    );
    assert!(
        said(&lost)
            .iter()
            .any(|line| line.contains("wand-material") && line.contains("stick"))
    );
}

#[test]
fn damaged_files_are_named_and_version_4_is_refused() {
    let folder = files("import-damaged");
    let write = |file: &str, text: &str| fs::write(folder.join(file), text).unwrap();
    write("Multiverse-Portals/portals.yml", "portals: [");
    write("Multiverse-Core/config.yml", "\tworld: 1");
    let mut lost = Vec::new();
    let taken = open(&folder).fill(&mut view(), &grounds(), &mut lost);
    assert_eq!((taken.portals, taken.worlds), (0, 2));
    let of_portals = lost.iter().filter(|one| one.file.contains("portals.yml"));
    assert_eq!(of_portals.count(), 2);

    write("Multiverse-Inventories/groups.yml", "groups: {a: [");
    let stops = Old::open(&folder, "world").unwrap_err();
    assert!(stops.len() == 1 && stops[0].file.ends_with("groups.yml"));
    write(
        "Multiverse-Core/worlds.yml",
        "worlds:\n  world:\n    ==: MVWorld\n",
    );
    let stops = Old::open(&folder, "world").unwrap_err();
    assert!(said(&stops)[1].contains("old-version"));

    assert_eq!(
        find([folder.join("no"), folder.clone()]),
        Some(folder.clone())
    );
    let named = find([folder.join("Multiverse-Core")]).unwrap();
    assert!(named.join("Multiverse-Core").is_dir());
}

#[test]
fn what_waits_for_worlds_survives_its_file() {
    let old = open(&files("import-waiting"));
    let mut view = view();
    old.fill(&mut view, &grounds(), &mut Vec::new());
    let mut waiting = Waiting::default();
    waiting.add(&old, &view);
    let waits = waiting.get(&key("arena")).unwrap();
    assert_eq!(waits.spawn.unwrap().at, [1.5, 64.0, -2.5]);
    assert!(waits.portals.contains("Exit"));
    assert_eq!(waiting.worlds().count(), 2);
    assert_eq!(Waiting::read(&waiting.to_text()).unwrap(), waiting);
    waiting.finish(&key("arena"));
    waiting.add(&old, &view);
    // Its spawn may have been moved since then.
    assert!(waiting.get(&key("arena")).unwrap().spawn.is_none());
    assert_eq!(Waiting::read(&waiting.to_text()).unwrap(), waiting);
    assert!(Waiting::read("done = 5\n[spawns]\na = [1]").is_err());
}
