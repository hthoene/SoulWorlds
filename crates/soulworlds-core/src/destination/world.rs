//! `[w:]<world>[:<direction>]`: the spawn of a world.

use std::sync::Arc;

use soulkit::message::Message;

use super::{Around, Destination, Kind, Read, Reader, Spot, Target, world_name};
use crate::name::Key;
use crate::view::View;

pub const KIND: Kind = Kind {
    words: &["w"],
    read,
    suggest: |offer| offer.worlds.to_vec(),
};

/// The directions with their yaw.
const DIRECTIONS: &[(&str, &str, f32)] = &[
    ("s", "south", 0.0),
    ("sw", "southwest", 45.0),
    ("w", "west", 90.0),
    ("nw", "northwest", 135.0),
    ("n", "north", 180.0),
    ("ne", "northeast", -135.0),
    ("e", "east", -90.0),
    ("se", "southeast", -45.0),
];

#[derive(Debug)]
struct Spawn {
    world: Key,
    yaw: Option<f32>,
}

fn read(text: &str, reader: &Reader<'_>) -> Result<Read, Message> {
    let whole = reader.world(text);
    // The key of a world can have a colon itself.
    if whole.is_err()
        && let Some((world, direction)) = text.rsplit_once(':')
        && let Ok(world) = reader.world(world)
    {
        let yaw = Some(yaw_of(direction)?);
        return Ok(Arc::new(Spawn { world, yaw }));
    }
    Ok(Arc::new(Spawn {
        world: whole?,
        yaw: None,
    }))
}

/// The yaw of a direction.
pub(super) fn yaw_of(direction: &str) -> Result<f32, Message> {
    let is_meant = |(short, long, _): &&(&str, &str, f32)| {
        direction.eq_ignore_ascii_case(short) || direction.eq_ignore_ascii_case(long)
    };
    let found = DIRECTIONS.iter().find(is_meant);
    found
        .map(|(.., yaw)| *yaw)
        .ok_or_else(|| Message::new("travel.not-a-direction").arg(direction))
}

/// The spawn of a world.
pub fn spawn_of(world: Key) -> Read {
    Arc::new(Spawn { world, yaw: None })
}

impl Destination for Spawn {
    fn kind(&self) -> &'static str {
        "w"
    }

    fn name(&self, view: &View) -> String {
        world_name(view, &self.world)
    }

    fn resolve(&self, _: &dyn Around) -> Result<Target, Message> {
        Ok(Target::spawn(self.world.clone(), self.yaw))
    }
}

impl Target {
    /// The spawn of a world, perhaps looking in another direction than its own.
    pub fn spawn(world: Key, yaw: Option<f32>) -> Self {
        Self {
            world,
            spot: Spot::Spawn { yaw },
            is_exact: false,
            thrown: None,
            needs_bed: false,
        }
    }
}
