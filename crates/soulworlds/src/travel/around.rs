//! What a destination asks about the one who goes and about others.

use std::cell::Cell;
use std::sync::Arc;

use soulkit::command::Sender;
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulkit_server::sdk::{Ctx, OfflinePlayer, Player, Result, Uuid, raw};
use soulworlds_core::destination::{self, Place};
use soulworlds_core::name::Key;
use soulworlds_core::view::View;

use crate::server::place_of;

/// What is known about the respawn point of a player in the game.
#[derive(Debug)]
pub enum Point {
    /// Nobody has looked yet: see [`Around::wants`].
    Unknown,
    /// There is this one, or none.
    Found(Option<Place>),
}

pub struct Around {
    view: Arc<View>,
    player: u128,
    asker: Sender,
    point: Point,
    wants: Cell<Option<Uuid>>,
}

impl Around {
    pub fn new(view: Arc<View>, player: u128, asker: Sender, point: Point) -> Self {
        Self {
            view,
            player,
            asker,
            point,
            wants: Cell::new(None),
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

    fn respawn(&self, name: Option<&str>) -> Option<Place> {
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
        point_in(&Compound::from_bytes(&data).ok()?)
    }
}

/// The respawn point of a player in the game. On the owner of the player.
pub fn respawn_point(ctx: &Ctx<'_>, player: Uuid) -> Result<Option<Place>> {
    let data = raw::entities::nbt_bytes(ctx, player)?;
    Ok(point_in(&Compound::from_bytes(&data)?))
}

/// The respawn point in a player's data: the block of the bed or anchor, or where a command has
/// put it. The journey looks for a safe place around it.
fn point_in(data: &Compound) -> Option<Place> {
    let point = data.get("respawn")?.as_compound()?;
    let Nbt::IntArray(pos) = point.get("pos")? else {
        return None;
    };
    let axis = |at: usize| pos.get(at).copied().map(f64::from);
    #[allow(
        clippy::cast_possible_truncation,
        reason = "an angle needs no more than the game keeps of it"
    )]
    let angle = |name| {
        let angle = point.get(name).and_then(Nbt::as_f64);
        angle.unwrap_or_default() as f32
    };
    let world = point.get("dimension").and_then(|world| world.as_str());
    Some(Place {
        world: Key::parse(world.unwrap_or("minecraft:overworld"))?,
        at: [axis(0)? + 0.5, axis(1)?, axis(2)? + 0.5],
        pitch: angle("pitch"),
        yaw: angle("yaw"),
    })
}
