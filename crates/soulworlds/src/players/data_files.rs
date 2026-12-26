//! The files a server keeps for its players, `<uuid>.dat`, taken from another server.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::read::GzDecoder;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::uuid;
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulworlds_core::carried::{Brought, Effect, Form, Found, Goods, Had, LastPlace, Stored, Then};
use soulworlds_core::group::{Mode, Share, Shares, Wants, Whose};
use soulworlds_core::import::players::Person;
use soulworlds_core::name::Key;
use soulworlds_core::view::View;

use super::data::{saved_place, saved_world};

/// No file of a player is larger.
const LARGEST: u64 = 64 << 20;
/// Where they lie within the folder of a world: up to 1.21, and since then.
const FOLDERS: [&str; 3] = ["", "playerdata", "players/data"];
/// The first version whose items have components in place of a tag.
const COMPONENTS: i32 = 3837;

/// Such a folder and the world whose sets they become.
#[derive(Clone, Debug)]
pub struct DataFiles {
    folder: PathBuf,
    world: Then,
    wants: Wants,
}

impl DataFiles {
    /// The files in a folder or in that of a world; `None` if there are none. Touches files.
    pub fn open(folder: &Path, world: &Key, view: &View) -> Option<Self> {
        let entry = &view.get(world)?.entry;
        let folder = FOLDERS.iter().map(|inner| folder.join(inner));
        let folder = folder.into_iter().find(|folder| !ids(folder).is_empty())?;
        Some(Self {
            folder,
            world: Then {
                identity: entry.identity,
                key: world.clone(),
            },
            wants: view.wants_of(&entry.name, world, entry.identity),
        })
    }

    /// Everybody there is a file for, by UUID. Touches files.
    pub fn people(&self) -> Vec<Person> {
        let person = |id| Person {
            id,
            name: uuid::write(id).into(),
        };
        ids(&self.folder).into_iter().map(person).collect()
    }

    /// Reads what somebody has. `has_modes`: each game mode has sets of its own here.
    pub fn read(
        &self,
        id: u128,
        has_modes: bool,
        goods: &mut dyn Goods,
        lost: &mut Vec<Problem>,
    ) -> Brought {
        let name = format!("{}.dat", uuid::write(id));
        let mut brought = Brought::default();
        let Some(data) = open(&self.folder.join(&name)) else {
            let what = Message::new("moving.players.damaged");
            lost.push(Problem::of(name, what));
            return brought;
        };
        let whole = |name: &str| data.get(name).and_then(Nbt::as_i64);
        let version = whole("DataVersion").and_then(|version| i32::try_from(version).ok());
        let mode = whole("playerGameType").and_then(|mode| u8::try_from(mode).ok());
        let mode = has_modes.then(|| Mode(mode.unwrap_or(0)));
        let mut all = shares(&data, version.unwrap_or(0));
        // Where they were belongs to this world if it was the only one there.
        let last = saved_place(&data).filter(|_| {
            let there = saved_world(&data);
            there.is_none_or(|there| there == self.world.key || there.short() == "overworld")
        });
        let last = last.map(|(at, [yaw, pitch])| LastPlace {
            world: self.world.clone(),
            at,
            yaw,
            pitch,
        });
        for (owner, shares) in self.wants.parts() {
            let own = all.extract_if(.., |(share, _)| shares.has(*share));
            let found = Found {
                shares: own.collect(),
                last: last.clone().filter(|_| shares.has(Share::LastLocation)),
            };
            let whose = Whose {
                owner: *owner,
                mode,
            };
            brought.add(whose, found, goods, &mut |share, slot| {
                lost.push(Problem {
                    key: format!("{}.{slot}", share.name()),
                    ..Problem::of(&*name, Message::new("moving.players.unknown-item"))
                });
            });
        }
        brought
    }
}

fn ids(folder: &Path) -> Vec<u128> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut ids: Vec<_> = files
        .filter_map(|file| uuid::read(file.file_name().to_str()?.strip_suffix(".dat")?))
        .collect();
    ids.sort_unstable();
    ids
}

fn open(path: &Path) -> Option<Compound> {
    let mut bytes = Vec::new();
    let file = fs::File::open(path).ok()?;
    let packed = GzDecoder::new(file).take(LARGEST);
    { packed }.read_to_end(&mut bytes).ok()?;
    Compound::from_bytes(&bytes).ok()
}

/// What the file says, by share.
fn shares(data: &Compound, version: i32) -> Vec<(Share, Had)> {
    let mut out = Vec::new();
    let mut rows = [
        (Share::InventoryContents, Vec::new()),
        (Share::ArmorContents, Vec::new()),
        (Share::OffHand, Vec::new()),
        (Share::EnderChest, Vec::new()),
    ];
    let mut put = |row: usize, slot: i64, item: Option<Stored>| {
        if let (Ok(slot), Some(item)) = (u8::try_from(slot), item) {
            rows[row].1.push((slot, item));
        }
    };
    let list = |name: &str| data.get(name).and_then(Nbt::as_list).unwrap_or_default();
    let slotted = |one: &Nbt| {
        let own = one.as_compound()?;
        Some((own.get("Slot")?.as_i64()?, item(own, version)))
    };
    for (slot, item) in list("Inventory").iter().filter_map(slotted) {
        match slot {
            100..=103 => put(1, slot - 100, item),
            -106 => put(2, 0, item),
            _ => put(0, slot, item),
        }
    }
    for (slot, item) in list("EnderItems").iter().filter_map(slotted) {
        put(3, slot, item);
    }
    // Later versions have these for themselves.
    let worn = data.get("equipment").and_then(Nbt::as_compound);
    for (name, row, slot) in [
        ("feet", 1, 0),
        ("legs", 1, 1),
        ("chest", 1, 2),
        ("head", 1, 3),
        ("offhand", 2, 0),
    ] {
        let own = worn.and_then(|worn| worn.get(name)?.as_compound());
        put(row, slot, own.and_then(|own| item(own, version)));
    }
    out.extend(rows.map(|(share, items)| (share, Had::Items(items))));
    for (names, share) in NUMBERS {
        let value = names.iter().find_map(|name| data.get(name)?.as_f64());
        out.extend(value.map(|value| (share, Had::Number(value))));
    }
    let base = attribute(data, "max_health");
    out.extend(base.map(|base| (Share::MaxHitPoints, Had::Number(base))));
    let effects = list("active_effects").iter().filter_map(effect).collect();
    out.push((Share::PotionEffects, Had::Effects(effects)));
    // What nobody shares is not asked for.
    out.retain(|(share, _)| Shares::ALL.has(*share));
    out
}

/// The numbers, each with its names in earlier and later versions.
const NUMBERS: [(&[&str], Share); 11] = [
    (&["Health"], Share::HitPoints),
    (&["Air"], Share::RemainingAir),
    (&["fall_distance", "FallDistance"], Share::FallDistance),
    (&["Fire"], Share::FireTicks),
    (&["foodLevel"], Share::FoodLevel),
    (&["foodSaturationLevel"], Share::Saturation),
    (&["foodExhaustionLevel"], Share::Exhaustion),
    (&["XpP"], Share::Xp),
    (&["XpLevel"], Share::Lvl),
    (&["XpTotal"], Share::TotalXp),
    (&["MaxAir"], Share::MaximumAir),
];

fn attribute(data: &Compound, name: &str) -> Option<f64> {
    let all = data.get("attributes").or_else(|| data.get("Attributes"));
    let mut all = all?.as_list()?.iter().filter_map(Nbt::as_compound);
    all.find_map(|one| {
        let id = one.get("id").or_else(|| one.get("Name"))?.as_str()?;
        // It was called `generic.max_health` once.
        let is_it = id.strip_prefix("minecraft:").unwrap_or(id);
        (is_it.strip_prefix("generic.").unwrap_or(is_it) == name)
            .then(|| one.get("base").or_else(|| one.get("Base"))?.as_f64())?
    })
}

fn effect(value: &Nbt) -> Option<Effect> {
    let own = value.as_compound()?;
    let whole = |name: &str| i32::try_from(own.get(name)?.as_i64()?).ok();
    let is_on = |name: &str, usual| own.get(name).and_then(Nbt::as_bool).unwrap_or(usual);
    let has_particles = is_on("show_particles", true);
    Some(Effect {
        id: Key::parse(own.get("id")?.as_str()?)?.as_str().into(),
        amplifier: whole("amplifier").unwrap_or(0),
        duration: whole("duration")?,
        flags: u32::from(is_on("ambient", false))
            | u32::from(!has_particles) << 1
            | u32::from(!is_on("show_icon", has_particles)) << 2,
    })
}

fn item(own: &Compound, version: i32) -> Option<Stored> {
    let id = Key::parse(own.get("id")?.as_str()?)?;
    let count = own.get("count").or_else(|| own.get("Count"));
    let count = count.map_or(Some(1), Nbt::as_i64)?;
    let count = u32::try_from(count).ok().filter(|count| *count > 0)?;
    if id.as_str() == "minecraft:air" {
        return None;
    }
    let is_plain = own.get("components").is_none() && own.get("tag").is_none();
    let form = if is_plain && version >= COMPONENTS {
        Form::Plain(id.as_str().into())
    } else {
        let mut own = own.clone();
        own.remove("Slot");
        Form::Whole(Arc::from(own.to_bytes()))
    };
    Some(Stored {
        version,
        count,
        form,
    })
}
