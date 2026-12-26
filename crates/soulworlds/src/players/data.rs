//! The record and the respawn point in the data of a player.

use soulkit_server::sdk::abi::data_type;
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulkit_server::sdk::{Ctx, Result, Uuid, raw};
use soulworlds_core::carried::{Point, Record};
use soulworlds_core::destination::{Place, Respawn};
use soulworlds_core::name::Key;

/// Under which name the record is kept, and what comes before it in the player's file.
pub const RECORD: &str = "record";
pub const VALUES: &str = "BukkitValues";
const SPACE: &str = "soulworlds";

/// The record in what the server has saved.
#[derive(Debug)]
pub enum Saved {
    /// It, or an empty one if there is none.
    Record(Record),
    /// It cannot be read. Once its player is there, it is set aside.
    Damaged,
}

/// The record in what the server has saved.
pub fn read_saved(data: &Compound) -> Saved {
    let values = data.get(VALUES).and_then(Nbt::as_compound);
    match values.and_then(|values| values.get(&format!("{SPACE}:{RECORD}"))) {
        None => Saved::Record(Record::default()),
        Some(Nbt::ByteArray(bytes)) => {
            let bytes: Vec<_> = bytes.iter().map(|byte| byte.cast_unsigned()).collect();
            Record::read(&bytes).map_or(Saved::Damaged, Saved::Record)
        }
        Some(_) => Saved::Damaged,
    }
}

/// The same; a damaged one counts as none until its player is there.
pub fn saved_record(data: &Compound) -> Record {
    match read_saved(data) {
        Saved::Record(record) => record,
        Saved::Damaged => Record::default(),
    }
}

/// The values beside it with another record, for the server to save.
pub fn with_record(data: &Compound, record: &Record) -> Compound {
    let values = data.get(VALUES).and_then(Nbt::as_compound);
    let mut values = values.cloned().unwrap_or_default();
    let bytes = record.to_bytes().into_iter().map(u8::cast_signed);
    values.insert(format!("{SPACE}:{RECORD}"), Nbt::ByteArray(bytes.collect()));
    values
}

/// Whether there is a record in it that cannot be read.
pub fn is_damaged(data: &Compound) -> bool {
    let values = data.get(VALUES).and_then(Nbt::as_compound);
    let Some(value) = values.and_then(|values| values.get(&format!("{SPACE}:{RECORD}"))) else {
        return false;
    };
    let Nbt::ByteArray(bytes) = value else {
        return true;
    };
    let bytes: Vec<_> = bytes.iter().map(|byte| byte.cast_unsigned()).collect();
    Record::read(&bytes).is_err()
}

/// The record of a player in the game; if it cannot be read, under which name it is set aside now.
/// On the owner of the player.
pub fn record(ctx: &Ctx<'_>, player: Uuid) -> Result<(Record, Option<String>)> {
    let one = ctx.entity(player);
    let Some((kind, bytes)) = one.data(RECORD)? else {
        return Ok((Record::default(), None));
    };
    if kind == data_type::BYTE_ARRAY
        && let Ok(record) = Record::read(&bytes)
    {
        return Ok((record, None));
    }
    // An earlier one that was set aside stays.
    let mut number = 1;
    let aside = loop {
        let name = format!("{RECORD}-damaged-{number}");
        match one.data(&name)? {
            Some(there) if there != (kind, bytes.clone()) => number += 1,
            Some(_) => break name,
            None => {
                one.set_data(&name, kind, &bytes)?;
                break name;
            }
        }
    };
    Ok((Record::default(), Some(aside)))
}

/// Writes it. The server saves it with everything else the player has.
pub fn put_record(ctx: &Ctx<'_>, player: Uuid, record: &Record) -> Result<()> {
    let bytes = record.to_bytes();
    let one = ctx.entity(player);
    one.set_data(RECORD, data_type::BYTE_ARRAY, &bytes)
}

/// The respawn point of a player in the game. On the owner of the player.
pub fn point(ctx: &Ctx<'_>, player: Uuid) -> Result<Option<Point>> {
    let data = raw::entities::nbt_bytes(ctx, player)?;
    Ok(point_in(&Compound::from_bytes(&data)?))
}

/// Gives a player another respawn point, or takes it away.
pub fn put_point(ctx: &Ctx<'_>, player: Uuid, point: Option<&Point>) -> Result<()> {
    let point = point.map_or_else(String::new, |point| {
        let ([x, y, z], forced) = (point.at, u8::from(point.is_forced));
        format!(
            "dimension:\"{}\",pos:[I;{x},{y},{z}],yaw:{:?}f,pitch:{:?}f,forced:{forced}b",
            point.world, point.yaw, point.pitch,
        )
    });
    ctx.entity(player)
        .merge_nbt(&format!("{{respawn:{{{point}}}}}"))
}

/// The respawn point in a player's data.
pub fn point_in(data: &Compound) -> Option<Point> {
    let point = data.get("respawn")?.as_compound()?;
    let Nbt::IntArray(pos) = point.get("pos")? else {
        return None;
    };
    let world = point.get("dimension").and_then(Nbt::as_str);
    Some(Point {
        world: world.map_or_else(|| Some(Key::main()), Key::parse)?,
        at: pos.as_slice().try_into().ok()?,
        yaw: angle(point.get("yaw")),
        pitch: angle(point.get("pitch")),
        is_forced: point.get("forced").and_then(Nbt::as_bool).unwrap_or(false),
    })
}

/// Where a respawn point is: the block of the bed or anchor, or where a command has put it. Whoever
/// goes there looks for a safe place around it.
pub fn respawn_of(point: Point) -> Respawn {
    let [x, y, z] = point.at.map(f64::from);
    Respawn {
        place: Place {
            world: point.world,
            at: [x + 0.5, y, z + 0.5],
            pitch: point.pitch,
            yaw: point.yaw,
        },
        is_forced: point.is_forced,
    }
}

/// The world the server has saved with a player.
pub fn saved_world(data: &Compound) -> Option<Key> {
    Key::parse(data.get("Dimension")?.as_str()?)
}

/// Where they were in it.
pub fn saved_place(data: &Compound) -> Option<([f64; 3], [f32; 2])> {
    let at: Option<Vec<_>> = data
        .get("Pos")?
        .as_list()?
        .iter()
        .map(Nbt::as_f64)
        .collect();
    let turned = data
        .get("Rotation")
        .and_then(Nbt::as_list)
        .unwrap_or_default();
    let at = at.filter(|at| at.iter().all(|axis| axis.is_finite()));
    Some((
        at?.try_into().ok()?,
        [angle(turned.first()), angle(turned.get(1))],
    ))
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "an angle needs no more than the game keeps of it"
)]
fn angle(from: Option<&Nbt>) -> f32 {
    let angle = from.and_then(Nbt::as_f64).unwrap_or_default() as f32;
    if angle.is_finite() { angle } else { 0.0 }
}
