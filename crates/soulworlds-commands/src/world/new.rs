//! What can be typed about a world that is not known yet.

use soulkit::command::kind::Choice;
use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulworlds_core::name::{Key, new_world};
use soulworlds_core::work::Spawn;
use soulworlds_core::world::Environment;
use soulworlds_core::world::property::{self, Properties, Property};

use crate::SoulWorlds;
use crate::kind::offer_values;

/// The kinds of worlds.
pub const ENVIRONMENT: Choice<Environment> = Choice(&[
    (&["normal"], Environment::Normal),
    (&["nether"], Environment::Nether),
    (&["the_end", "end"], Environment::End),
]);

/// The farthest a world goes from its middle, and up or down.
const FARTHEST: f64 = 30_000_000.0;
const HIGHEST: f64 = 2048.0;

/// The name of a new world, and its key.
#[derive(Clone, Copy, Debug)]
pub struct NewName;

impl Kind<SoulWorlds> for NewName {
    type Value = (Box<str>, Key);

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Self::Value, Fault> {
        new_world(text).map_err(|why| Fault::all(text, why.message()))
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("world.new.name")
    }
}

/// A seed: a number, or a text that stands for one as in `server.properties`.
#[derive(Clone, Copy, Debug)]
pub struct Seed;

impl Kind<SoulWorlds> for Seed {
    type Value = i64;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<i64, Fault> {
        Ok(text.parse().unwrap_or_else(|_| {
            // How the game has always made a number of a text; the same text has to give the same
            // world here.
            let number = |sum: i32, unit| sum.wrapping_mul(31).wrapping_add(i32::from(unit));
            text.encode_utf16().fold(0, number).into()
        }))
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("world.new.seed")
    }
}

/// Where a new world begins: `x,y,z` or `x,y,z:pitch:yaw`.
#[derive(Clone, Copy, Debug)]
pub struct Begin;

impl Kind<SoulWorlds> for Begin {
    type Value = Spawn;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Spawn, Fault> {
        spawn(text).ok_or_else(|| Fault::all(text, Message::new("world.new.not-a-spawn")))
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("world.new.spawn")
    }
}

fn spawn(text: &str) -> Option<Spawn> {
    let mut parts = text.split(':');
    let mut numbers = parts.next()?.split(',').map(|one| one.parse::<f64>().ok());
    let at = [numbers.next()??, numbers.next()??, numbers.next()??];
    let [x, y, z] = at;
    let is_there = x.abs() <= FARTHEST && y.abs() <= HIGHEST && z.abs() <= FARTHEST;
    // The server keeps no pitch for a spawn, so it is only read.
    let yaw = match (parts.next(), parts.next()) {
        (None, _) => 0.0,
        (Some(pitch), Some(yaw)) => {
            let pitch: f32 = pitch.parse().ok()?;
            let yaw: f32 = yaw.parse().ok()?;
            (pitch.abs() <= 90.0 && yaw.is_finite()).then_some(yaw)?
        }
        (Some(_), None) => return None,
    };
    let is_whole = is_there && numbers.next().is_none() && parts.next().is_none();
    is_whole.then_some(Spawn { at, yaw })
}

/// A property and what it shall be.
type Given = (&'static Property<Properties>, String);

/// Properties with their values: `pvp=false,hunger=false`. A piece without `=` is a further value
/// of the list before it.
#[derive(Clone, Copy, Debug)]
pub struct Values;

impl Kind<SoulWorlds> for Values {
    type Value = Vec<Given>;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Vec<Given>, Fault> {
        let mut all: Vec<(Given, usize)> = Vec::new();
        let mut start = 0;
        for piece in text.split(',') {
            let end = start + piece.len();
            let fault = |what| Fault::new(start..end, what);
            match (piece.split_once('='), all.last_mut()) {
                (Some((name, value)), _) => {
                    let unknown = || Message::new("modify.change.unknown").arg(name);
                    let property = property::find(name)
                        .ok_or_else(|| Fault::new(start..start + name.len(), unknown()))?;
                    all.push(((property, value.to_owned()), start));
                }
                (None, Some(((_, value), _))) => {
                    value.push(',');
                    value.push_str(piece);
                }
                (None, None) => return Err(fault(Message::new("world.new.no-value"))),
            }
            let Some(((property, value), from)) = all.last() else {
                continue;
            };
            let set = property.set(&mut Properties::default(), value);
            set.map_err(|why| Fault::new(*from..end, why))?;
            start = end + 1;
        }
        Ok(all.into_iter().map(|(given, _)| given).collect())
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        let piece = offers.typed.rfind(',').map_or(0, |comma| comma + 1);
        if let Some((name, _)) = offers.typed[piece..].split_once('=') {
            offers.from(piece + name.len() + 1);
            if let Some(property) = property::find(name) {
                offer_values(property, caller, offers);
            }
        } else {
            offers.from(piece);
            for property in property::all() {
                offers.add(&format!("{}=", property.name()));
            }
        }
    }

    fn explain(&self) -> Message {
        Message::new("world.new.values")
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Somebody;

    use super::*;
    use crate::testing::Town;

    #[test]
    fn a_text_gives_the_number_the_game_makes_of_it() {
        let anna = Somebody::player(Town::new("seeds", &[]).seen());
        let seed = |text| Seed.parse(text, &anna).unwrap();
        assert_eq!([seed("5"), seed("-9223372036854775808")], [5, i64::MIN]);
        // Known from the documentation of Java's `String.hashCode`: s[0]*31^(n-1) + ... + s[n-1].
        assert_eq!([seed("a"), seed("ab"), seed("")], [97, 97 * 31 + 98, 0]);
        assert_eq!(seed("Glacier"), 1_772_835_215);
    }

    #[test]
    fn a_spawn_has_three_numbers_and_perhaps_two_angles() {
        let read = |text| spawn(text).map(|spawn| (spawn.at, spawn.yaw));
        assert_eq!(read("1,64.5,-3"), Some(([1.0, 64.5, -3.0], 0.0)));
        assert_eq!(read("1,64,3:10:-90"), Some(([1.0, 64.0, 3.0], -90.0)));
        for wrong in [
            "",
            "1,2",
            "1,2,3,4",
            "1,2,3:4",
            "1,2,3:91:0",
            "1,2,3:4:5:6",
            "1,nan,3",
            "inf,2,3",
            "1,2,3:4:nan",
            "31000000,2,3",
            "1,9000,3",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
