//! `a:<anchor>`: a place somebody has given a name.

use std::sync::Arc;

use soulkit::message::Message;

use super::{Around, Destination, Kind, Read, Reader, Target};
use crate::view::View;

pub const KIND: Kind = Kind {
    words: &["a"],
    read,
    suggest: |offer| offer.anchors.to_vec(),
};

#[derive(Debug)]
struct ToAnchor(Box<str>);

fn read(text: &str, reader: &Reader<'_>) -> Result<Read, Message> {
    let anchor = reader.view.anchors.find(text);
    let anchor = anchor.ok_or_else(|| Message::new("travel.no-anchor").arg(text))?;
    Ok(Arc::new(ToAnchor(anchor.name.clone())))
}

impl Destination for ToAnchor {
    fn kind(&self) -> &'static str {
        "a"
    }

    fn name(&self, _: &View) -> String {
        self.0.to_string()
    }

    fn resolve(&self, around: &dyn Around) -> Result<Target, Message> {
        let view = around.view();
        let gone = || Message::new("travel.no-anchor").arg(&*self.0);
        let anchor = view.anchors.find(&self.0).ok_or_else(gone)?;
        if anchor.is_lost(view) {
            let world = anchor.place.world.short();
            return Err(Message::new("travel.anchor.lost").arg(&*self.0).arg(world));
        }
        Ok(Target::at(anchor.place.clone()))
    }
}
