//! `ll:<world>`: where the one who goes was last in a world or its group, else its spawn.

use std::sync::Arc;

use soulkit::message::Message;

use super::{Around, Destination, Kind, Read, Reader, Target, world_name};
use crate::name::Key;
use crate::view::View;

pub const KIND: Kind = Kind {
    words: &["ll"],
    read,
    suggest: |offer| offer.worlds.to_vec(),
};

#[derive(Debug)]
struct Last(Key);

fn read(text: &str, reader: &Reader<'_>) -> Result<Read, Message> {
    Ok(Arc::new(Last(reader.world(text)?)))
}

impl Destination for Last {
    fn kind(&self) -> &'static str {
        "ll"
    }

    fn name(&self, view: &View) -> String {
        world_name(view, &self.0)
    }

    fn resolve(&self, around: &dyn Around) -> Result<Target, Message> {
        let last = around.last(&self.0).map(Target::at);
        Ok(last.unwrap_or_else(|| Target::spawn(self.0.clone(), None)))
    }
}
