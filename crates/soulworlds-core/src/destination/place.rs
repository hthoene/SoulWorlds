//! Places as they are typed: `x,y,z`, where `~` counts from the one who goes.

use soulkit::message::Message;

use super::Reader;
use crate::name::Key;

/// The server takes nobody farther than this.
const FARTHEST: f64 = 30_000_000.0;
const HIGHEST: f64 = 20_000_000.0;

/// A place in a world and where one looks there.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The world.
    pub world: Key,
    /// The coordinates.
    pub at: [f64; 3],
    /// How far down one looks, in degrees.
    pub pitch: f32,
    /// The direction one looks, in degrees.
    pub yaw: f32,
}

/// Three coordinates, each of them perhaps counted from somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Spot([(bool, f64); 3]);

impl Spot {
    pub fn read(text: &str) -> Result<Self, Message> {
        let wrong = || Message::new("travel.not-coordinates").arg(text);
        let mut parts = text.split(',');
        let mut spot = [(false, 0.0); 3];
        for (axis, most) in spot.iter_mut().zip([FARTHEST, HIGHEST, FARTHEST]) {
            let part = parts.next().ok_or_else(wrong)?.trim();
            let digits = part.strip_prefix('~');
            *axis = match digits {
                Some("") => (true, 0.0),
                _ => (
                    digits.is_some(),
                    number(digits.unwrap_or(part), most).ok_or_else(wrong)?,
                ),
            };
        }
        parts
            .next()
            .is_none()
            .then_some(Self(spot))
            .ok_or_else(wrong)
    }

    /// The coordinates, counted from there.
    pub fn from(self, here: Option<[f64; 3]>) -> Result<[f64; 3], Message> {
        let needs_place = self.0.iter().any(|(is_relative, _)| *is_relative);
        if needs_place && here.is_none() {
            return Err(Message::new("travel.needs-place"));
        }
        let here = here.unwrap_or_default();
        let mut at = [0.0; 3];
        for (axis, most) in [FARTHEST, HIGHEST, FARTHEST].into_iter().enumerate() {
            let (is_relative, value) = self.0[axis];
            let start = if is_relative { here[axis] } else { 0.0 };
            at[axis] = (start + value).clamp(-most, most);
        }
        Ok(at)
    }
}

fn number(text: &str, most: f64) -> Option<f64> {
    text.parse()
        .ok()
        .filter(|number: &f64| number.abs() <= most)
}

/// An angle or a speed.
pub(super) fn degrees(text: &str) -> Result<f32, Message> {
    let read = text.trim().parse().ok();
    read.filter(|angle: &f32| angle.abs() <= 36_000.0)
        .ok_or_else(|| Message::new("travel.not-a-number").arg(text))
}

/// Splits `<world>:<x>,<y>,<z>:…` into the world, the coordinates and what follows. The key of a
/// world can have a colon itself.
pub(super) fn split(text: &str) -> Option<(&str, &str, Option<&str>)> {
    let mut start = 0;
    for part in text.split(':') {
        let end = start + part.len();
        if start > 0 && part.contains(',') {
            return Some((&text[..start - 1], part, text.get(end + 1..)));
        }
        start = end + 1;
    }
    None
}

/// Two angles as `<pitch>:<yaw>`, or none.
pub(super) fn angles(text: Option<&str>) -> Result<Option<[f32; 2]>, Message> {
    let Some(text) = text else {
        return Ok(None);
    };
    let (pitch, yaw) = text
        .split_once(':')
        .ok_or_else(|| Message::new("travel.not-angles").arg(text))?;
    Ok(Some([degrees(pitch)?.clamp(-90.0, 90.0), degrees(yaw)?]))
}

/// A place as `[world:]x,y,z[,pitch,yaw]`, the way commands that keep one take it.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    world: Option<Key>,
    at: Spot,
    angles: [f32; 2],
}

impl Wanted {
    /// Reads one, or says what is wrong with it.
    pub fn read(text: &str, reader: &Reader<'_>) -> Result<Self, Message> {
        let (world, rest) = match text.rsplit_once(':') {
            Some((world, rest)) => (Some(reader.world(world)?), rest),
            None => (None, text),
        };
        let wrong = || Message::new("travel.not-a-place").arg(text);
        let mut angles = [0.0; 2];
        let parts: Vec<_> = rest.split(',').collect();
        let at = match *parts {
            [_, _, _] => rest,
            [x, y, z, pitch, yaw] => {
                angles = [degrees(pitch)?.clamp(-90.0, 90.0), degrees(yaw)?];
                rest.get(..x.len() + y.len() + z.len() + 2).unwrap_or(rest)
            }
            _ => return Err(wrong()),
        };
        let at = Spot::read(at)?;
        Ok(Self { world, at, angles })
    }

    /// The place, for somebody who is there. Without a world it is theirs.
    pub fn place(self, here: Option<&Place>) -> Result<Place, Message> {
        let world = self.world.or_else(|| here.map(|here| here.world.clone()));
        let [pitch, yaw] = self.angles;
        Ok(Place {
            world: world.ok_or_else(|| Message::new("travel.needs-world"))?,
            at: self.at.from(here.map(|here| here.at))?,
            pitch,
            yaw,
        })
    }
}
