//! `pl:<player>`: to somebody in the game.

use std::sync::Arc;

use soulkit::message::Message;

use super::{Around, Destination, Kind, Read, Reader, Spot, Target};
use crate::destination::Place;
use crate::view::View;

pub const KIND: Kind = Kind {
    words: &["pl"],
    read,
    suggest: |offer| offer.players.to_vec(),
};

#[derive(Debug)]
struct ToPlayer(Box<str>);

fn read(text: &str, _: &Reader<'_>) -> Result<Read, Message> {
    if text.is_empty() || text.contains(char::is_whitespace) {
        return Err(Message::new("travel.no-player").arg(text));
    }
    Ok(Arc::new(ToPlayer(text.into())))
}

impl Destination for ToPlayer {
    fn kind(&self) -> &'static str {
        "pl"
    }

    fn name(&self, _: &View) -> String {
        self.0.to_string()
    }

    fn resolve(&self, around: &dyn Around) -> Result<Target, Message> {
        let place = around.player(&self.0);
        let gone = || Message::new("travel.no-player").arg(&*self.0);
        place.map(Target::at).ok_or_else(gone)
    }
}

impl Target {
    /// Near a place, where it is safe.
    pub fn at(place: Place) -> Self {
        Self {
            world: place.world,
            spot: Spot::At {
                at: place.at,
                pitch: place.pitch,
                yaw: place.yaw,
            },
            is_exact: false,
            thrown: None,
            needs_bed: false,
        }
    }
}
