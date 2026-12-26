//! What is kept with players, in words for a trial.

use std::collections::BTreeMap;

use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulkit_server::sdk::{Ctx, OfflinePlayer, Result, Uuid};
use soulworlds_core::carried::{Form, Record, Stored};
use soulworlds_core::group::{Owner, Whose};

use super::{Players, data};

type Counts = BTreeMap<String, u32>;

/// How many there are of each item.
fn counted(items: impl IntoIterator<Item = Stored>) -> Result<Counts> {
    let mut all = Counts::new();
    for item in items {
        let name = match &item.form {
            Form::Plain(name) => name.to_string(),
            Form::Whole(form) => {
                let form = Compound::from_bytes(form)?;
                let id = form.get("id").and_then(|id| id.as_str());
                id.unwrap_or_default().to_owned()
            }
        };
        *all.entry(name).or_insert(0) += item.count;
    }
    Ok(all)
}

/// What somebody owes, by number, and which numbers have come to them.
fn on_the_way(record: &Record) -> Result<String> {
    let owed = record.owed().into_iter();
    let owed = owed.map(|owed| Ok((owed.number.to_string(), counted(owed.items())?)));
    let owed = owed.collect::<Result<BTreeMap<_, _>>>()?;
    Ok(format!("owes {owed:?} got {:?}", record.got()))
}

impl Players {
    /// What everybody has who is away, one line for each.
    pub fn away() -> Result<Vec<String>> {
        let mut lines = Vec::new();
        for (player, name) in OfflinePlayer::all()? {
            if player.online()?.is_some() {
                continue;
            }
            let Some(bytes) = player.saved_data()? else {
                continue;
            };
            let data = Compound::from_bytes(&bytes)?;
            let record = data::saved_record(&data);
            let mut all = counted(record.stored_items())?;
            let lists = ["Inventory", "EnderItems"].map(|name| data.get(name)?.as_list());
            let lists = lists.into_iter().flatten().flatten();
            let worn = data.get("equipment").and_then(Nbt::as_compound);
            let worn = worn
                .into_iter()
                .flat_map(Compound::iter)
                .map(|(_, item)| item);
            for item in lists.chain(worn).filter_map(Nbt::as_compound) {
                let Some(id) = item.get("id").and_then(Nbt::as_str) else {
                    continue;
                };
                let count = item.get("count").and_then(Nbt::as_i64).unwrap_or(1);
                *all.entry(id.to_owned()).or_insert(0) += u32::try_from(count).unwrap_or(0);
            }
            lines.push(format!(
                "{name} is away with {all:?} {}",
                on_the_way(&record)?
            ));
        }
        Ok(lines)
    }

    /// What the record of a player in the game says, for a trial.
    pub fn describe(ctx: &Ctx<'_>, player: Uuid) -> Result<String> {
        let (record, _) = data::record(ctx, player)?;
        let world = |world: soulworlds_core::carried::Then| {
            let identity = world.identity.map_or(0, |identity| identity.0);
            format!("{}={identity:032x}", world.key.short())
        };
        let beds: Vec<_> = record.kept_beds().map(|bed| world(bed.world)).collect();
        let places = record.places().map(|place| {
            let [x, y, z] = place.at;
            format!("{}@{x:.1},{y:.1},{z:.1}", world(place.world))
        });
        let places: Vec<_> = places.collect();
        let whose = |whose: &Whose| {
            let owner = match whose.owner {
                Owner::World(identity) => format!("{:032x}", identity.0),
                Owner::Group(number) => format!("group-{number:016x}"),
            };
            whose
                .mode
                .map_or(owner.clone(), |mode| format!("{owner}/{}", mode.0))
        };
        let wears = record.wears();
        let wears = wears
            .iter()
            .map(|(own, shares)| format!("{}:{}", whose(own), shares.names().join("+")));
        let wears: Vec<_> = wears.collect();
        let sets = record
            .sets()
            .map(|set| format!("{}:{}", whose(&set.whose), set.shares().names().join("+")));
        let sets: Vec<_> = sets.collect();
        let stored = counted(record.stored_items())?;
        Ok(format!(
            "at {} bed {} beds {beds:?} places {places:?} wears {wears:?} sets {sets:?} stored {stored:?} \
             bytes {} {}",
            record.at().map_or_else(|| "none".into(), world),
            record
                .bed()
                .map_or_else(|| "none".into(), |bed| world(bed.world)),
            record.to_bytes().len(),
            on_the_way(&record)?,
        ))
    }
}
