//! Places with names, for destinations such as `a:hub`.

use soulkit::message::Message;

use crate::destination::Place;
use crate::named::{All, Named};
use crate::view::View;
use crate::world::Identity;

/// The longest name.
pub(crate) const LONGEST: usize = 64;

/// A place with a name.
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    /// What it is called, with its capitals.
    pub name: Box<str>,
    /// Where it is.
    pub place: Place,
    /// Which world it was set in. Another one that has got the name since then is not meant.
    pub identity: Option<Identity>,
}

/// All of them.
pub type Anchors = All<Anchor>;

impl Named for Anchor {
    fn name(&self) -> &str {
        &self.name
    }
}

impl Anchor {
    /// A place with a name, in the world that has this name now.
    pub fn new(name: &str, place: Place, view: &View) -> Self {
        let world = view.get(&place.world);
        Self {
            name: name.into(),
            identity: world.and_then(|world| world.entry.identity),
            place,
        }
    }

    /// Whether the world it was set in is gone, or another one has its name now.
    pub fn is_lost(&self, view: &View) -> bool {
        let world = view.get(&self.place.world);
        let now = world.and_then(|world| world.entry.identity);
        matches!((self.identity, now), (Some(own), Some(now)) if own != now)
            // Without an identity the world may be one SoulWorlds has never known.
            || (self.identity.is_some() && world.is_none())
    }
}

/// Whether an anchor can be called so; otherwise what is wrong.
pub fn check_name(name: &str) -> Result<(), Message> {
    // It stands in destinations, in permissions and between commas.
    let is_fine = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    if name.is_empty() || name.chars().count() > LONGEST || !name.chars().all(is_fine) {
        return Err(Message::new("travel.anchor.name").arg(LONGEST));
    }
    Ok(())
}
