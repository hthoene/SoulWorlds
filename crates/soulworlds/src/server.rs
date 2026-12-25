//! What commands ask the server for.

use soulkit::command::Sender;
use soulkit_server::sdk::abi::players::PlayerPosition;
use soulkit_server::sdk::{Player, Uuid, World, WorldHandle};
use soulworlds_commands::{Person, Server};
use soulworlds_core::destination::Place;
use soulworlds_core::name::Key;
use soulworlds_core::view::{View, WorldNumber};

use crate::worlds::Worlds;

/// The key of a loaded world, also of one SoulWorlds does not know.
pub fn key_of(view: &View, world: WorldHandle) -> Option<Key> {
    let number = WorldNumber {
        index: world.index,
        generation: world.generation,
    };
    let known = view.at(number).map(|world| world.entry.key.clone());
    known.or_else(|| Key::parse(&World(world).dimension().ok()?))
}

/// Where a player stands and looks.
pub fn place_of(view: &View, at: &PlayerPosition) -> Option<Place> {
    Some(Place {
        world: key_of(view, at.world)?,
        at: [at.pos.x, at.pos.y, at.pos.z],
        pitch: at.pitch,
        yaw: at.yaw,
    })
}

impl Server for Worlds {
    fn change(&self, edit: &mut dyn FnMut(&mut View)) {
        Self::change(self, edit);
    }

    fn people(&self, asker: Sender) -> Vec<Person> {
        let hidden = match asker {
            Sender::Player(id) => Player::new(Uuid::from_u128(id)).hidden(),
            _ => Ok(Vec::new()),
        };
        // They have just left; nobody sees the answer.
        let hidden = hidden.unwrap_or_default().into_iter();
        let hidden: Vec<_> = hidden.map(Uuid::to_u128).collect();
        let view = self.view();
        let person = |at: PlayerPosition| {
            let world = key_of(&view, at.world)?;
            let name = Player::new(at.player).name().ok()?;
            Some(Person { name, world })
        };
        let all = Player::positions().unwrap_or_default().into_iter();
        all.filter(|at| !hidden.contains(&at.player.to_u128()))
            .filter_map(person)
            .collect()
    }

    fn awake(&self) -> Vec<String> {
        self.awake()
    }
}
