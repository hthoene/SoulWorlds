use std::path::Path;
use std::sync::Arc;

use super::*;
use crate::carried::{Came, Counted, Form, Import, Now, Record, Stored};
use crate::group::Group;
use crate::import::tests::{files, grounds, view};
use crate::world::Identity;

const ANNA: u128 = 0xa;

/// Knows everything but one item.
struct Shop;

impl Goods for Shop {
    fn version(&self) -> i32 {
        7
    }

    fn renew(&mut self, item: &Stored) -> Option<Form> {
        let is_known = |form: &Form| !matches!(form, Form::Plain(id) if &**id == "mod:gone");
        is_known(&item.form).then(|| item.form.clone())
    }
}

fn write(folder: &Path, file: &str, text: &str) {
    let path = folder.join(INVENTORIES).join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn item(id: &str, count: u32) -> String {
    format!(r#"{{"==":"ItemStack","DataVersion":5,"id":"{id}","count":{count}}}"#)
}

fn set(slots: &[(u8, &str, u32)], more: &str) -> String {
    let slots = slots
        .iter()
        .map(|(slot, id, count)| format!(r#""{slot}":{}"#, item(id, *count)));
    let slots = slots.collect::<Vec<_>>().join(",");
    format!(r#"{{"SURVIVAL":{{"inventoryContents":{{{slots}}}{more}}}}}"#)
}

/// The sample folder with a player whose last world is `last`, and the worlds after the import.
fn players(name: &str, last: &str) -> (Old, View) {
    let old = Old::open(&files(name), "world").unwrap();
    let mut view = view();
    old.fill(&mut view, &grounds(), &mut Vec::new());
    let mut settings = old.settings(&view.settings, &mut Vec::new());
    // So that one world has everything for itself.
    let sharing = &mut settings.inventories.share_handling;
    sharing.default_ungrouped_worlds = false;
    view.set(Arc::new(settings));
    view.has_inventories = true;
    let there = old.folder().to_owned();
    write(
        &there,
        NAMES,
        &format!(r#"{{"{}":"Anna"}}"#, uuid::write(ANNA)),
    );
    let own = format!(r#"{{"playerData":{{"lastWorld":"{last}","lastKnownName":"Anna"}}}}"#);
    write(&there, &format!("players/{}.json", uuid::write(ANNA)), &own);
    (old, view)
}

fn bring(
    old: &Old,
    view: &View,
    record: &mut Record,
    number: u64,
) -> (Came, Vec<Counted>, Vec<Problem>) {
    let mut lost = Vec::new();
    let shelves = old.shelves(view, &mut lost);
    let people = shelves.people(&mut lost);
    let person = people.iter().find(|one| one.id == ANNA).unwrap();
    let brought = shelves.read(person, (None, None), view, &mut Shop, &mut lost);
    let now = Now {
        view,
        others: &|_| None,
    };
    let import = Import {
        number,
        source: 0,
        replaces: false,
    };
    let brought = record.bring(&brought, import, &now);
    (brought.came, brought.sets, lost)
}

fn items(record: &Record) -> u32 {
    record.stored_items().map(|item| item.count).sum()
}

const HAT: &str = r#","armorContents":{"3":{"v":5,"type":"IRON_HELMET","amount":1},"0":{"type":"X","meta":{}}},"stats":{"hp":"7.5","el":"3","xp":"many"},"potions":[{"==":"PotionEffect","effect":"minecraft:speed","duration":90,"amplifier":1,"ambient":true,"has-particles":true,"has-icon":false}],"lastLocation":{"==":"L","world":"sky_islands","x":1.5,"y":70.0,"z":2.0,"pitch":0.0,"yaw":90.0},"bedSpawnLocation":{"world":"Arena","respawnType":"BED","x":3.0,"y":64.0,"z":-1.0}"#;

fn whose(owner: Owner) -> Whose {
    Whose { owner, mode: None }
}

#[test]
fn a_player_gets_each_set_but_the_one_in_use() {
    let (old, view) = players("players-all", "world");
    let there = old.folder().to_owned();
    let stone = ("minecraft:stone", 5);
    write(
        &there,
        "groups/default/Anna.json",
        &set(&[(0, stone.0, 60)], ""),
    );
    write(
        &there,
        "worlds/world/Anna.json",
        &set(&[(0, stone.0, 60)], ""),
    );
    write(
        &there,
        "groups/arenas/Anna.json",
        &set(&[(0, stone.0, 5), (7, "mod:gone", 2)], HAT),
    );
    // What the group has counts, not what the world had before.
    write(
        &there,
        "worlds/Arena/Anna.json",
        &set(&[(0, stone.0, 33)], HAT),
    );
    write(
        &there,
        "worlds/sky_islands/Anna.json",
        &set(&[(35, stone.0, 9)], HAT),
    );
    write(&there, "worlds/sky_islands/Nobody.json", "{}");
    write(&there, "worlds/gone/Anna.json", "{}");

    let mut record = Record::default();
    let (came, sets, lost) = bring(&old, &view, &mut record, 1);
    assert_eq!(came, Came::Yes);
    let default = whose(Owner::Group(Group::new("default").number));
    let arenas = whose(Owner::Group(Group::new("arenas").number));
    let islands = whose(Owner::World(Identity(3)));
    let find = |whose| *sets.iter().find(|one| one.whose == whose).unwrap();
    assert_eq!((find(default).before, find(default).after), (60, 0));
    assert!(find(default).is_live);
    assert_eq!((find(arenas).before, find(arenas).after), (8, 8));
    assert_eq!((find(islands).before, find(islands).after), (10, 10));
    assert_eq!(items(&record), 18);
    assert_eq!(record.wears(), [(default, record.wears()[0].1)]);
    let last = record.last_location(islands.owner).unwrap();
    assert_eq!(
        (last.world.identity, last.at),
        (Some(Identity(3)), [1.5, 70.0, 2.0])
    );

    let said: Vec<_> = lost
        .iter()
        .map(|one| format!("{} {}: {:?}", one.file, one.key, one.what))
        .collect();
    for part in [
        "worlds/sky_islands/Nobody.json : ",
        "worlds/gone : ",
        "arenas/Anna.json SURVIVAL.inventory_contents.7: ",
        "arenas/Anna.json SURVIVAL.armorContents.0: ",
        "sky_islands/Anna.json SURVIVAL.stats.xp: ",
    ] {
        assert!(
            said.iter().any(|one| one.contains(part)),
            "{part}: {said:#?}"
        );
    }
}

#[test]
fn repeating_doubles_nothing_and_leaves_what_was_used() {
    let (old, view) = players("players-again", "world");
    let there = old.folder().to_owned();
    let arenas = "groups/arenas/Anna.json";
    write(
        &there,
        arenas,
        &set(&[(0, "minecraft:stone", 5), (1, "mod:gone", 2)], ""),
    );
    let mut record = Record::default();
    assert_eq!(bring(&old, &view, &mut record, 1).0, Came::Yes);
    let first = record.clone();
    assert_eq!(bring(&old, &view, &mut record, 1).0, Came::Already);
    assert_eq!(record, first);
    // Nobody has touched it, so what the files say now counts.
    write(
        &there,
        arenas,
        &set(&[(0, "minecraft:stone", 6), (1, "mod:gone", 2)], ""),
    );
    assert_eq!(bring(&old, &view, &mut record, 2).0, Came::Yes);
    assert_eq!(items(&record), 8);
    assert!(record.play() && !record.play());
    let played = record.clone();
    assert_eq!(bring(&old, &view, &mut record, 3).0, Came::Played);
    assert_eq!(record, played);
}

#[test]
fn what_somebody_has_here_already_stays() {
    let (old, view) = players("players-own", "world");
    let there = old.folder().to_owned();
    write(
        &there,
        "groups/arenas/Anna.json",
        &set(&[(0, "minecraft:stone", 5)], ""),
    );
    write(
        &there,
        "worlds/sky_islands/Anna.json",
        &set(&[(0, "minecraft:stone", 9)], ""),
    );
    // They have been here before, and are in a world that has a group only now.
    let mut record = Record::default();
    let arena = view
        .worlds()
        .iter()
        .find(|world| &*world.entry.name == "Arena")
        .unwrap();
    record.set_at(&Then {
        identity: arena.entry.identity,
        key: arena.entry.key.clone(),
    });
    record.wear(&[(
        whose(Owner::World(Identity(2))),
        Shares::of(&[Share::InventoryContents, Share::HitPoints]),
    )]);
    let (came, sets, _) = bring(&old, &view, &mut record, 1);
    assert_eq!(came, Came::Yes);
    let arenas = whose(Owner::Group(Group::new("arenas").number));
    let find = |whose| *sets.iter().find(|one| one.whose == whose).unwrap();
    assert!(find(arenas).is_live && find(arenas).after == 0);
    assert_eq!(items(&record), 9);
    let own = |whose, share| record.wears().contains(&(whose, Shares::of(&[share])));
    assert!(own(arenas, Share::InventoryContents));
    assert!(own(whose(Owner::World(Identity(2))), Share::HitPoints));
    // And once more: the set is there.
    assert_eq!(bring(&old, &view, &mut record, 2).0, Came::Yes);
    assert_eq!(items(&record), 9);
}

#[test]
fn damaged_files_are_named_and_the_others_come() {
    let (old, view) = players("players-damaged", "gone");
    let there = old.folder().to_owned();
    write(&there, "groups/arenas/Anna.json", "{\"SURVIVAL\": {");
    write(
        &there,
        "worlds/sky_islands/Anna.json",
        &set(&[(0, "minecraft:stone", 9)], ""),
    );
    let mut record = Record::default();
    let (came, _, lost) = bring(&old, &view, &mut record, 1);
    assert_eq!((came, items(&record)), (Came::Yes, 9));
    assert!(
        lost.iter()
            .any(|one| one.file.ends_with("arenas/Anna.json"))
    );
}

#[test]
fn a_change_that_is_done_does_not_make_somebody_known() {
    let (old, view) = players("players-done", "world");
    let there = old.folder().to_owned();
    write(
        &there,
        "groups/arenas/Anna.json",
        &set(&[(0, "minecraft:stone", 5)], ""),
    );
    let mut record = Record::default();
    record.set_done(7);
    for number in [1, 2] {
        let (came, _, _) = bring(&old, &view, &mut record, number);
        assert_eq!(
            (came, items(&record), record.done()),
            (Came::Yes, 5, 7),
            "{number}"
        );
    }
}
