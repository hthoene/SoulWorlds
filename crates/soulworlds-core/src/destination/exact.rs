//! `e:<world>:<x>,<y>,<z>[:<pitch>:<yaw>]` and `e:@here`: exactly there.

use std::sync::Arc;

use soulkit::message::Message;

use super::place::{Spot, angles, split};
use super::{Around, Destination, Kind, Offer, Place, Read, Reader, Target, world_name};
use crate::name::Key;
use crate::view::View;

/// Where the one who goes is.
const HERE: &str = "@here";

pub const KIND: Kind = Kind {
    words: &["e"],
    read,
    suggest,
};

#[derive(Debug)]
struct Exact {
    /// `None` for where one is.
    world: Option<Key>,
    at: Spot,
    /// `None` for where one looks.
    angles: Option<[f32; 2]>,
}

fn read(text: &str, reader: &Reader<'_>) -> Result<Read, Message> {
    if text.eq_ignore_ascii_case(HERE) {
        return Ok(Arc::new(Exact {
            world: None,
            at: Spot::read("~,~,~")?,
            angles: None,
        }));
    }
    let (world, at, rest) = split(text).ok_or_else(|| Message::new("travel.not-exact"))?;
    Ok(Arc::new(Exact {
        world: Some(reader.world(world)?),
        at: Spot::read(at)?,
        angles: angles(rest)?,
    }))
}

/// Every world with the coordinates of the sender.
pub(super) fn suggest(offer: &Offer<'_>) -> Vec<String> {
    let [x, y, z] = offer.here.unwrap_or([0, 64, 0]);
    let there = offer
        .worlds
        .iter()
        .map(|world| format!("{world}:{x},{y},{z}"));
    let here = offer.here.map(|_| HERE.to_owned());
    here.into_iter().chain(there).collect()
}

impl Destination for Exact {
    fn kind(&self) -> &'static str {
        "e"
    }

    fn name(&self, view: &View) -> String {
        let world = self.world.as_ref();
        world.map_or_else(|| HERE.to_owned(), |world| world_name(view, world))
    }

    fn resolve(&self, around: &dyn Around) -> Result<Target, Message> {
        let here = around.here();
        let needs_place = || Message::new("travel.needs-place");
        let world = self.world.clone();
        let world = world.or_else(|| here.as_ref().map(|here| here.world.clone()));
        let looks = here.as_ref().map(|here| [here.pitch, here.yaw]);
        let [pitch, yaw] = self.angles.or(looks).unwrap_or_default();
        let place = Place {
            world: world.ok_or_else(needs_place)?,
            at: self.at.from(here.map(|here| here.at))?,
            pitch,
            yaw,
        };
        Ok(Target {
            is_exact: true,
            ..Target::at(place)
        })
    }
}
