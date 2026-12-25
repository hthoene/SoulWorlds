//! `ca:<world>:<x>,<y>,<z>:<pitch>:<yaw>:<speed>`: exactly there, and thrown in that direction.

use std::sync::Arc;

use soulkit::message::Message;

use super::place::{Spot, angles, degrees, split};
use super::{Around, Destination, Kind, Place, Read, Reader, Target, world_name};
use crate::name::Key;
use crate::view::View;

/// The server throws nobody faster along an axis, in blocks per tick.
const FASTEST: f64 = 10.0;

pub const KIND: Kind = Kind {
    words: &["ca"],
    read,
    suggest: |offer| {
        let [x, y, z] = offer.here.unwrap_or([0, 64, 0]);
        let worlds = offer.worlds.iter();
        worlds
            .map(|world| format!("{world}:{x},{y},{z}:-45:0:2"))
            .collect()
    },
};

#[derive(Debug)]
struct Cannon {
    world: Key,
    at: Spot,
    angles: [f32; 2],
    speed: f32,
}

fn read(text: &str, reader: &Reader<'_>) -> Result<Read, Message> {
    let wrong = || Message::new("travel.not-a-cannon");
    let (world, at, rest) = split(text).ok_or_else(wrong)?;
    let (turned, speed) = rest
        .and_then(|rest| rest.rsplit_once(':'))
        .ok_or_else(wrong)?;
    Ok(Arc::new(Cannon {
        world: reader.world(world)?,
        at: Spot::read(at)?,
        angles: angles(Some(turned)).ok().flatten().ok_or_else(wrong)?,
        speed: degrees(speed)?,
    }))
}

/// The motion of somebody who looks there. One that is too fast keeps its direction.
fn thrown([pitch, yaw]: [f32; 2], speed: f32) -> [f64; 3] {
    let (pitch, yaw) = (f64::from(pitch).to_radians(), f64::from(yaw).to_radians());
    let ahead = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let motion = ahead.map(|axis| axis * f64::from(speed));
    let most = motion
        .iter()
        .fold(FASTEST, |most, axis| axis.abs().max(most));
    motion.map(|axis| axis * FASTEST / most)
}

impl Destination for Cannon {
    fn kind(&self) -> &'static str {
        "ca"
    }

    fn name(&self, view: &View) -> String {
        world_name(view, &self.world)
    }

    fn resolve(&self, around: &dyn Around) -> Result<Target, Message> {
        let [pitch, yaw] = self.angles;
        let place = Place {
            world: self.world.clone(),
            at: self.at.from(around.here().map(|here| here.at))?,
            pitch,
            yaw,
        };
        Ok(Target {
            is_exact: true,
            thrown: Some(thrown(self.angles, self.speed)),
            ..Target::at(place)
        })
    }
}
