//! A file of a player: for each game mode what they have, under the names its other files have not.

use std::collections::HashMap;

use serde_json::Value;
use soulkit::message::Message;

use super::item;
use crate::carried::{Bed, Effect, Found, Had, LastPlace, Then};
use crate::group::{Mode, Share, Shares};
use crate::name::Key;

/// The game modes, by the number of the game.
const MODES: [&str; 4] = ["SURVIVAL", "CREATIVE", "ADVENTURE", "SPECTATOR"];
/// The rows of slots.
const ITEMS: [(&str, Share); 3] = [
    ("inventoryContents", Share::InventoryContents),
    ("armorContents", Share::ArmorContents),
    ("enderChestContents", Share::EnderChest),
];
/// The numbers, each a text.
const NUMBERS: [(&str, Share); 12] = [
    ("hp", Share::HitPoints),
    ("mhp", Share::MaxHitPoints),
    ("ra", Share::RemainingAir),
    ("ma", Share::MaximumAir),
    ("fd", Share::FallDistance),
    ("ft", Share::FireTicks),
    ("fl", Share::FoodLevel),
    ("sa", Share::Saturation),
    ("ex", Share::Exhaustion),
    ("xp", Share::Xp),
    ("el", Share::Lvl),
    ("txp", Share::TotalXp),
];
/// How the server shows an effect, as bits.
const AMBIENT: u32 = 1;
const HIDES_PARTICLES: u32 = 2;
const HIDES_ICON: u32 = 4;

/// The worlds by the names its files have.
#[derive(Debug)]
pub struct Places<'a>(pub(super) &'a HashMap<String, Then>);

/// The game mode with this word.
pub(super) fn mode(word: &str) -> Option<Mode> {
    let at = (0..).zip(MODES).find(|(_, own)| *own == word);
    at.map(|(number, _)| Mode(number))
}

pub(super) fn word(mode: Mode) -> &'static str {
    MODES.get(usize::from(mode.0)).copied().unwrap_or_default()
}

/// Reads those shares of a set that belong to its world or group. What is wrong goes to `say`, with
/// where it stands.
pub(super) fn read(
    profile: &Value,
    shares: Shares,
    worlds: &Places<'_>,
    say: &mut dyn FnMut(&str, Message),
) -> Found {
    let mut set = Found::default();
    let wrong = || Message::new("moving.players.wrong");
    for (name, share) in ITEMS.into_iter().filter(|(_, share)| shares.has(*share)) {
        let mut items = Vec::new();
        for (slot, value) in profile[name].as_object().into_iter().flatten() {
            let read = slot.parse::<u8>().map_err(|_| wrong());
            let read = read.and_then(|slot| Ok((slot, item::read(value)?)));
            match read {
                Ok((slot, Some(item))) => items.push((slot, item)),
                Ok((_, None)) => {}
                Err(why) => say(&format!("{name}.{slot}"), why),
            }
        }
        items.sort_unstable_by_key(|(slot, _)| *slot);
        if !profile[name].is_null() {
            set.shares.push((share, Had::Items(items)));
        }
    }
    let hand = &profile["offHandItem"];
    if shares.has(Share::OffHand) && !hand.is_null() {
        match item::read(hand) {
            Ok(item) => {
                let items = item.map(|item| (0, item)).into_iter().collect();
                set.shares.push((Share::OffHand, Had::Items(items)));
            }
            Err(why) => say("offHandItem", why),
        }
    }
    let stats = &profile["stats"];
    for (name, share) in NUMBERS.into_iter().filter(|(_, share)| shares.has(*share)) {
        let value = &stats[name];
        if value.is_null() {
            continue;
        }
        let number = value
            .as_str()
            .map_or_else(|| value.as_f64(), |text| text.parse().ok());
        match number.filter(|number| number.is_finite()) {
            Some(number) => set.shares.push((share, Had::Number(number))),
            None => say(&format!("stats.{name}"), wrong()),
        }
    }
    if shares.has(Share::PotionEffects)
        && let Some(all) = profile["potions"].as_array()
    {
        let mut effects = Vec::new();
        for one in all {
            match effect(one) {
                Some(effect) => effects.push(effect),
                None => say("potions", wrong()),
            }
        }
        set.shares
            .push((Share::PotionEffects, Had::Effects(effects)));
    }
    let bed = &profile["bedSpawnLocation"];
    if shares.has(Share::BedSpawn) && !bed.is_null() {
        match place(bed, worlds) {
            Ok(place) => {
                let kind = bed["respawnType"].as_str().unwrap_or_default();
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "a cast to a smaller number stops at its limits"
                )]
                let at = place.at.map(|axis| axis.floor() as i32);
                set.shares.push((
                    Share::BedSpawn,
                    Had::Bed(Bed {
                        world: place.world,
                        at,
                        yaw: place.yaw,
                        pitch: place.pitch,
                        is_forced: !["BED", "ANCHOR"].contains(&kind),
                    }),
                ));
            }
            Err(why) => say("bedSpawnLocation", why),
        }
    }
    let last = &profile["lastLocation"];
    if shares.has(Share::LastLocation) && !last.is_null() {
        match place(last, worlds) {
            Ok(place) => set.last = Some(place),
            Err(why) => say("lastLocation", why),
        }
    }
    set
}

fn place(value: &Value, worlds: &Places<'_>) -> Result<LastPlace, Message> {
    let wrong = || Message::new("moving.players.wrong");
    let number = |name: &str| value[name].as_f64().filter(|number| number.is_finite());
    let at = number("x").zip(number("y")).zip(number("z"));
    let ((x, y), z) = at.ok_or_else(wrong)?;
    let world = value["world"].as_str().ok_or_else(wrong)?;
    let there = worlds.0.get(&world.to_lowercase());
    let there = there.ok_or_else(|| Message::new("moving.import.no-world").arg(world))?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "an angle needs no more than the game keeps of it"
    )]
    let angle = |name| number(name).unwrap_or_default() as f32;
    Ok(LastPlace {
        world: there.clone(),
        at: [x, y, z],
        yaw: angle("yaw"),
        pitch: angle("pitch"),
    })
}

fn effect(value: &Value) -> Option<Effect> {
    let whole = |name: &str| i32::try_from(value[name].as_i64()?).ok();
    let is_on = |name: &str, usual| value[name].as_bool().unwrap_or(usual);
    let bit = |is_set, bit| if is_set { bit } else { 0 };
    Some(Effect {
        id: Key::parse(value["effect"].as_str()?)?.as_str().into(),
        amplifier: whole("amplifier")?,
        duration: whole("duration")?,
        flags: bit(is_on("ambient", false), AMBIENT)
            | bit(!is_on("has-particles", true), HIDES_PARTICLES)
            | bit(!is_on("has-icon", true), HIDES_ICON),
    })
}
