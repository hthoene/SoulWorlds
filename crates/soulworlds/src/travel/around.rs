//! What a destination asks about the one who goes and about others.

use std::cell::Cell;
use std::sync::Arc;

use soulkit::command::Sender;
use soulkit_server::sdk::nbt::Compound;
use soulkit_server::sdk::{OfflinePlayer, Player, Uuid};
use soulworlds_core::destination::{self, Place, Respawn};
use soulworlds_core::name::Key;
use soulworlds_core::view::View;

use crate::players::{Lasts, saved_point};
use crate::server::place_of;

/// What is known about the respawn point of a player in the game.
#[derive(Debug)]
pub enum Point {
    /// Nobody has looked yet: see [`Around::wants`].
    Unknown,
    /// There is this one, or none.
    Found(Option<Respawn>),
}

/// The answers, for one who goes.
#[derive(Debug)]
pub struct Around {
    view: Arc<View>,
    player: u128,
    asker: Sender,
    point: Point,
    wants: Cell<Option<Uuid>>,
    lasts: Lasts,
}

impl Around {
    /// `point` is that of the player somebody has asked for.
    pub fn new(view: Arc<View>, player: u128, asker: Sender, point: Point, lasts: Lasts) -> Self {
        Self {
            view,
            player,
            asker,
            point,
            wants: Cell::new(None),
            lasts,
        }
    }

    /// The player in the game whose respawn point somebody has to look up. What was found without
    /// it does not count.
    pub fn wants(&self) -> Option<Uuid> {
        self.wants.get()
    }
}

impl destination::Around for Around {
    fn view(&self) -> &View {
        &self.view
    }

    fn here(&self) -> Option<Place> {
        super::here(&self.view, self.player)
    }

    fn player(&self, name: &str) -> Option<Place> {
        let player = Player::find(name).ok()?;
        if let Sender::Player(asker) = self.asker {
            let hidden = Player::new(Uuid::from_u128(asker)).hidden().ok()?;
            let is_it = |other: &Uuid| other.to_u128() == player.uuid().to_u128();
            if hidden.iter().any(is_it) {
                return None;
            }
        }
        place_of(&self.view, &player.position().ok()?)
    }

    fn last(&self, world: &Key) -> Option<Place> {
        self.lasts.of(&self.view, self.player, None, world)
    }

    fn respawn(&self, name: Option<&str>) -> Option<Respawn> {
        if let Point::Found(point) = &self.point {
            return point.clone();
        }
        let online = match name {
            Some(name) => Player::find(name).ok(),
            None => Some(Player::new(Uuid::from_u128(self.player))),
        };
        if let Some(player) = online {
            self.wants.set(Some(player.uuid()));
            return None;
        }
        let (player, _) = OfflinePlayer::find(name?).ok()?;
        let data = player.saved_data().ok()??;
        saved_point(&self.view, &Compound::from_bytes(&data).ok()?)
    }
}
