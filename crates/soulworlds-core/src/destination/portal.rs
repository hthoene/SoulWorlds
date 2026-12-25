//! `p:<portal>[:<direction>]`: the middle of a portal, at its bottom.

use std::sync::Arc;

use soulkit::message::Message;

use super::world::yaw_of;
use super::{Around, Destination, Kind, Place, Read, Reader, Target};
use crate::view::View;

pub const KIND: Kind = Kind {
    words: &["p"],
    read,
    suggest: |offer| offer.portals.to_vec(),
};

#[derive(Debug)]
struct ToPortal {
    name: Box<str>,
    yaw: f32,
}

fn none(name: &str) -> Message {
    Message::new("portal.none").arg(name)
}

fn read(text: &str, reader: &Reader<'_>) -> Result<Read, Message> {
    let (name, direction) = match text.split_once(':') {
        Some((name, direction)) => (name, Some(direction)),
        None => (text, None),
    };
    let portal = reader.view.portals().find(name);
    let portal = portal.ok_or_else(|| none(name))?;
    Ok(Arc::new(ToPortal {
        name: portal.name.clone(),
        yaw: direction.map_or(Ok(0.0), yaw_of)?,
    }))
}

impl Destination for ToPortal {
    fn kind(&self) -> &'static str {
        "p"
    }

    fn name(&self, _: &View) -> String {
        self.name.to_string()
    }

    fn resolve(&self, around: &dyn Around) -> Result<Target, Message> {
        let view = around.view();
        let portal = view.portals().find(&self.name);
        let portal = portal.ok_or_else(|| none(&self.name))?;
        if portal.is_gone(view) {
            let world = portal.world.short();
            return Err(Message::new("portal.lost").arg(&*self.name).arg(world));
        }
        Ok(Target::at(Place {
            world: portal.world.clone(),
            at: portal.middle(),
            pitch: 0.0,
            yaw: self.yaw,
        }))
    }
}
