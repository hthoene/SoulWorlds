//! What commands ask the server for.

use std::sync::Arc;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::abi::players::PlayerPosition;
use soulkit_server::sdk::{Player, Uuid, World, WorldHandle};
use soulworlds_commands::{AtBorder, Person, Server};
use soulworlds_core::destination::Place;
use soulworlds_core::name::Key;
use soulworlds_core::rule::Purge;
use soulworlds_core::rule::game::GameRule;
use soulworlds_core::view::View;
use soulworlds_core::work::Operation;

use crate::keep::{Keeper, game};
use crate::opened::{find, number};
use crate::works::Works;

/// The key of a loaded world, also of one SoulWorlds does not know.
pub fn key_of(view: &View, world: WorldHandle) -> Option<Key> {
    let known = view.at(number(world)).map(|world| world.entry.key.clone());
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

/// Everything commands reach the server through.
#[derive(Clone, Debug)]
pub struct Around {
    pub works: Works,
    pub keeper: Keeper,
}

impl Server for Around {
    fn change(&self, by: Sender, edit: &mut dyn FnMut(&mut View)) {
        self.works.worlds().change_for(Some(by), edit);
    }

    fn game_rules(&self) -> Arc<[GameRule]> {
        game::all()
    }

    fn game_rule(&self, world: &Key, rule: &GameRule) -> Option<String> {
        find(world).ok()??.game_rule(&rule.name).ok()
    }

    fn set_game_rule(&self, world: &Key, rule: &GameRule, value: &str) -> Result<(), Message> {
        let gone = || Message::new("travel.not-loaded").arg(world.short());
        let there = find(world).ok().flatten().ok_or_else(gone)?;
        let set = there.set_game_rule(&rule.name, value);
        set.map_err(|why| Message::new("rule.refused").arg(why.to_string()))
    }

    fn border(&self, world: &Key, look: AtBorder, asker: Sender) -> Result<(), Message> {
        self.keeper.border(world, look, asker)
    }

    fn purge(&self, world: &Key, purge: Purge, asker: Sender) -> Result<(), Message> {
        self.keeper.purge(world, purge, asker)
    }

    fn work(&self, operation: Box<dyn Operation>, asker: Sender) -> Result<(), Message> {
        self.works.ask(operation, asker)
    }

    fn draw_seed(&self) -> i64 {
        Works::draw_seed()
    }

    fn people(&self, asker: Sender) -> Vec<Person> {
        let hidden = match asker {
            Sender::Player(id) => Player::new(Uuid::from_u128(id)).hidden(),
            _ => Ok(Vec::new()),
        };
        // They have just left; nobody sees the answer.
        let hidden = hidden.unwrap_or_default().into_iter();
        let hidden: Vec<_> = hidden.map(Uuid::to_u128).collect();
        let view = self.works.worlds().view();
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
        self.works.worlds().awake()
    }
}
