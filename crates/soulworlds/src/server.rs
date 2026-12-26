//! What commands ask the server for.

use std::sync::Arc;
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::abi::players::PlayerPosition;
use soulkit_server::sdk::nbt::Compound;
use soulkit_server::sdk::{OfflinePlayer, Player, Uuid, World, WorldHandle};
use soulkit_server::trouble;
use soulworlds_commands::{
    Asker, AtBorder, Counted, Moving, Person, Registered, Server, ShowUsage, Weighed,
};
use soulworlds_core::destination::Place;
use soulworlds_core::name::Key;
use soulworlds_core::rule::Purge;
use soulworlds_core::rule::game::GameRule;
use soulworlds_core::view::View;
use soulworlds_core::work::Operation;
use soulworlds_core::work::order::Order;

use crate::keep::{Keeper, game};
use crate::moving::Moves;
use crate::opened::{find, number};
use crate::usage;
use crate::works::{self, Works};

/// How long the size of a world is looked up, and until when players are counted behind it.
const WEIGHING: Duration = Duration::from_secs(1);
const COUNTING: Duration = Duration::from_secs(2);

/// Those who have their last position or their bed in a world, the newest players first.
fn players_of(world: &Key, is_late: &dyn Fn() -> bool) -> Counted {
    let mut all = OfflinePlayer::all().unwrap_or_default();
    all.sort_unstable_by_key(|(player, _)| std::cmp::Reverse(player.last_seen));
    let there = find(world).ok().flatten();
    let here = Player::positions().unwrap_or_default().into_iter();
    let here = here.filter(|at| there.is_some_and(|there| at.world == there.0));
    let here: Vec<_> = here.map(|at| at.player.to_u128()).collect();
    let mut number = 0;
    for (player, _) in all {
        if is_late() {
            return Counted {
                number,
                is_all: false,
            };
        }
        // Whose data cannot be read is not counted.
        let data = player.saved_data().ok().flatten();
        let data = data.and_then(|data| Compound::from_bytes(&data).ok());
        // What is saved of somebody in the game may be older.
        let is_there = here.iter().any(|own| *own == player.uuid.to_u128());
        let is_home = is_there || data.is_some_and(|data| is_at_home(&data, world));
        number += u64::from(is_home);
    }
    Counted {
        number,
        is_all: true,
    }
}

fn is_at_home(data: &Compound, world: &Key) -> bool {
    let is_it = |id: Option<&str>| id.and_then(Key::parse).as_ref() == Some(world);
    let bed = data.get("respawn").and_then(|bed| bed.as_compound());
    is_it(data.get("Dimension").and_then(|id| id.as_str()))
        || is_it(bed.and_then(|bed| bed.get("dimension")?.as_str()))
}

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
    pub moves: Moves,
}

impl Server for Around {
    fn change(&self, by: Sender, edit: &mut dyn FnMut(&mut View)) {
        self.works.worlds().change_for(Some(by), edit);
    }

    fn game_rules(&self) -> Arc<[GameRule]> {
        game::all()
    }

    fn generators(&self) -> Vec<Registered> {
        let all = World::generators().unwrap_or_else(|why| {
            trouble::note("the generators of plugins", &why);
            Vec::new()
        });
        let all = all.into_iter().map(|one| Registered {
            name: one.name,
            plugin: one.plugin,
        });
        all.collect()
    }

    fn last_save(&self, world: &Key) -> Result<Option<u64>, Message> {
        let gone = || Message::new("travel.not-loaded").arg(world.short());
        let there = find(world).ok().flatten().ok_or_else(gone)?;
        let saved = there.last_save().map_err(|why| {
            trouble::note("the last save of a world", &why);
            gone()
        })?;
        Ok(saved.map(|millis| u64::try_from(millis / 1000).unwrap_or_default()))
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

    fn border(&self, world: &Key, look: AtBorder, asker: Asker) -> Result<(), Message> {
        self.keeper.border(world, look, asker)
    }

    fn purge(&self, world: &Key, purge: Purge, asker: Asker) -> Result<(), Message> {
        self.keeper.purge(world, purge, asker)
    }

    fn open_question(&self) -> Option<u64> {
        self.works.worlds().others().open()
    }

    fn close_question(&self, number: u64) -> Message {
        self.works.worlds().others().close(number)
    }

    fn work(
        &self,
        operation: Box<dyn Operation>,
        asker: Asker,
        order: Option<Arc<Order>>,
    ) -> Result<(), Message> {
        self.works.ask(operation, asker, order)
    }

    fn weigh(&self, world: &Key) -> Weighed {
        let began = Instant::now();
        let (number, is_all) = self.works.weigh(world, &|| began.elapsed() > WEIGHING);
        Weighed {
            bytes: Counted { number, is_all },
            players: players_of(world, &|| began.elapsed() > COUNTING),
        }
    }

    fn usage(&self, show: ShowUsage, asker: Asker) {
        usage::gather(&self.works, show, asker);
    }

    fn now(&self) -> u64 {
        works::now()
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

    fn take_over(&self, what: Moving, asker: Asker) -> Result<Vec<Message>, Message> {
        self.moves.take_over(what, asker)
    }

    fn awake(&self) -> Vec<String> {
        self.works.worlds().awake()
    }
}
