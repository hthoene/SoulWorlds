//! Where players in the game were last in worlds that remember it. Their record knows it as well, but
//! only the world they are in can read that, and journeys begin elsewhere.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use soulworlds_core::carried::{LastPlace, Record};
use soulworlds_core::destination::Place;
use soulworlds_core::group::Owner;
use soulworlds_core::name::Key;
use soulworlds_core::view::View;

use super::{lock, now};

/// Clones share it.
#[derive(Clone, Debug, Default)]
pub struct Lasts(Arc<Mutex<HashMap<u128, Places>>>);

type Places = Vec<(Owner, LastPlace)>;

impl Lasts {
    /// Takes over what a record says, if worlds remember places at all.
    pub fn follow(&self, view: &View, player: u128, record: &Record) {
        if view.remembers_places() {
            lock(&self.0).insert(player, record.last_locations());
        }
    }

    /// Somebody has left the game.
    pub fn forget(&self, player: u128) {
        lock(&self.0).remove(&player);
    }

    /// Where somebody goes who sets out for a world, if not to where they want; see
    /// [`Now::last_location`](soulworlds_core::carried::Now::last_location).
    pub fn of(&self, view: &View, player: u128, from: Option<&Key>, to: &Key) -> Option<Place> {
        if !view.remembers_places() {
            return None;
        }
        let places = lock(&self.0).get(&player).cloned()?;
        now(view).last_location(&places, from, to)
    }
}
