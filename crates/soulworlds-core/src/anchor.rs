//! Places with names, for destinations such as `a:hub`.

use std::sync::Arc;

use soulkit::message::Message;

use crate::destination::Place;
use crate::view::View;
use crate::world::Identity;

/// The longest name.
const LONGEST: usize = 64;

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

/// All of them. Cheap to clone.
#[derive(Clone, Debug, Default)]
pub struct Anchors {
    /// By name in small letters.
    all: Arc<Vec<Arc<Anchor>>>,
    /// Whether their file cannot be read. As long as it is so, none is set or deleted.
    pub is_closed: bool,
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

impl Anchors {
    /// These. Of several with the same name the last one counts.
    pub fn new(anchors: impl IntoIterator<Item = Anchor>) -> Self {
        let mut all = Self::default();
        for anchor in anchors {
            all.set(anchor);
        }
        all
    }

    /// All by name.
    pub fn all(&self) -> &[Arc<Anchor>] {
        &self.all
    }

    /// The one with this name, in any case.
    pub fn find(&self, name: &str) -> Option<&Anchor> {
        self.place(name).ok().map(|at| &*self.all[at])
    }

    /// Puts one in; one with the same name goes.
    pub fn set(&mut self, anchor: Anchor) {
        let at = self.place(&anchor.name);
        let all = Arc::make_mut(&mut self.all);
        match at {
            Ok(at) => all[at] = Arc::new(anchor),
            Err(at) => all.insert(at, Arc::new(anchor)),
        }
    }

    /// Takes one out.
    pub fn take(&mut self, name: &str) -> Option<Arc<Anchor>> {
        let at = self.place(name).ok()?;
        Some(Arc::make_mut(&mut self.all).remove(at))
    }

    fn place(&self, name: &str) -> Result<usize, usize> {
        let name = name.to_lowercase();
        self.all
            .binary_search_by(|anchor| anchor.name.to_lowercase().cmp(&name))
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
