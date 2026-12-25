//! What commands ask the server for.

use soulkit::command::Sender;
use soulkit_server::sdk::abi::players::PlayerPosition;
use soulkit_server::sdk::{Player, Uuid, World};
use soulworlds_commands::{Person, Server};
use soulworlds_core::name::Key;
use soulworlds_core::view::{View, WorldNumber};

use crate::worlds::Worlds;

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
            let number = WorldNumber {
                index: at.world.index,
                generation: at.world.generation,
            };
            let known = view.at(number).map(|world| world.entry.key.clone());
            let world = known.or_else(|| Key::parse(&World(at.world).dimension().ok()?))?;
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
