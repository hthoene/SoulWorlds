//! `r:<player>` and `r:@self`: where somebody respawns. `b:<player>` and `b:playerbed` are the
//! same in texts of earlier versions of the original.

use std::sync::Arc;

use soulkit::message::Message;

use super::{Around, Destination, Kind, Read, Reader, Target};
use crate::view::View;

/// The one who goes.
const SELF: &str = "@self";
const FORMER_SELF: &str = "playerbed";

pub const KIND: Kind = Kind {
    words: &["r", "b"],
    read,
    suggest: |offer| {
        let players = offer.players.iter().cloned();
        [SELF.to_owned()].into_iter().chain(players).collect()
    },
};

/// `None` for the one who goes.
#[derive(Debug)]
struct ToRespawn(Option<Box<str>>);

fn read(text: &str, _: &Reader<'_>) -> Result<Read, Message> {
    let is_self = [SELF, FORMER_SELF]
        .iter()
        .any(|own| own.eq_ignore_ascii_case(text));
    if text.is_empty() || text.contains(char::is_whitespace) {
        return Err(Message::new("travel.no-player").arg(text));
    }
    Ok(Arc::new(ToRespawn((!is_self).then(|| text.into()))))
}

/// Where the one who goes respawns.
pub fn own_respawn() -> Read {
    Arc::new(ToRespawn(None))
}

impl Destination for ToRespawn {
    fn kind(&self) -> &'static str {
        "r"
    }

    fn name(&self, _: &View) -> String {
        self.0.as_deref().unwrap_or(SELF).to_owned()
    }

    fn resolve(&self, around: &dyn Around) -> Result<Target, Message> {
        let place = around.respawn(self.0.as_deref());
        place.map(Target::at).ok_or_else(|| match &self.0 {
            Some(name) => Message::new("travel.no-respawn-of").arg(&**name),
            None => Message::new("travel.no-respawn"),
        })
    }
}
