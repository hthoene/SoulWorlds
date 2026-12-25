//! What the steps ask of the server. All of it can be called from any thread.

use std::io;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulkit_server::sdk::abi::worlds::{environment, world_create_flag};
use soulkit_server::sdk::{
    Ctx, Location, NewWorld, Owner, Player, Result, Vec3, World, error, scheduler,
};
use soulkit_server::trouble;
use soulworlds_core::name::Key;
use soulworlds_core::view::View;
use soulworlds_core::work::{Loaded, Opening, Server, Spawn};
use soulworlds_core::world::Environment;

use super::{Works, lock};
use crate::folders::MAIN;
use crate::opened::{About, find, number};

/// The server around a turn; with the context of the start, a world is open at once.
pub struct Here<'a> {
    pub works: &'a Works,
    pub ctx: Option<&'a Ctx<'a>>,
}

impl Server for Here<'_> {
    fn find(&self, key: &Key) -> Loaded {
        let world = match find(key) {
            Ok(Some(world)) => world,
            Ok(None) => return Loaded::Gone,
            // Nobody knows, so nobody may touch its folder: this looks again.
            Err(_) => return Loaded::Opening,
        };
        match About::of(world) {
            Ok(about) if about.is_loaded => {
                // The event may come only after this.
                if self.works.0.worlds.view().get(key).is_some() {
                    self.works.opened(world);
                }
                Loaded::Open(number(world.0))
            }
            _ => Loaded::Opening,
        }
    }

    fn open(&self, key: &Key, how: &Opening) -> std::result::Result<(), String> {
        let mut new = NewWorld::new(key.short()).environment(match how.environment {
            Environment::Normal => environment::NORMAL,
            Environment::Nether => environment::NETHER,
            Environment::End => environment::THE_END,
        });
        if !how.generator.is_empty() {
            new = new.generator(&how.generator);
        }
        if let Some(seed) = how.seed {
            new = new.seed(seed);
        }
        if !how.has_structures {
            new = new.flags(world_create_flag::NO_STRUCTURES);
        }
        if how.is_old {
            new = new.flags(world_create_flag::EXISTING);
        }
        if let Some(spawn) = how.spawn {
            let [x, y, z] = spawn.at;
            new = new.spawn(Vec3 { x, y, z }, spawn.yaw);
        }
        let opened = self.ctx.map_or_else(|| new.create(), |ctx| new.open(ctx));
        opened.map(drop).map_err(|why| why.to_string())
    }

    fn aim(&self, key: &Key, spawn: Spawn) {
        let [x, y, z] = spawn.at;
        let aimed = World::find(key.as_str()).and_then(|world| {
            let to = Location {
                world: world.0,
                pos: Vec3 { x, y, z },
                yaw: spawn.yaw,
                pitch: spawn.pitch,
            };
            scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
                ctx.world(to.world).set_spawn_point(&to)
            })
        });
        if let Err(why) = aimed {
            trouble::note("the direction of a spawn", &why);
            error!("the spawn of {} has no pitch: {why}", key.as_str());
        }
    }

    fn unload(&self, key: &Key, is_saved: bool) -> std::result::Result<(), String> {
        let unloaded = World::find(key.as_str()).and_then(|world| world.unload(is_saved));
        unloaded.map_err(|why| why.to_string())
    }

    fn delete(&self, key: &Key) -> std::result::Result<(), String> {
        World::delete(key.short()).map_err(|why| why.to_string())
    }

    fn people(&self, key: &Key) -> Vec<Box<str>> {
        let there = players_in(key).filter_map(|player| player.name().ok());
        there.map(Into::into).collect()
    }

    fn send_away(&self, key: &Key) {
        if let Err(why) = send_to_main(key.clone()) {
            trouble::note("sending players away", &why);
            error!("players stay in {}: {why}", key.as_str());
        }
    }

    fn is_configured(&self, key: &Key) -> bool {
        lock(&self.works.0.configured).contains(key)
    }

    fn is_backing_up(&self) -> bool {
        self.works.0.is_backing_up.load(Ordering::Relaxed)
    }

    fn view(&self) -> Arc<View> {
        self.works.0.worlds.view()
    }

    fn change(&self, edit: &mut dyn FnMut(&mut View)) {
        self.works.0.worlds.change(edit);
    }

    fn save(&self) -> io::Result<()> {
        self.works.0.worlds.save()
    }
}

/// The players in a world.
fn players_in(key: &Key) -> impl Iterator<Item = Player> + use<> {
    let world = find(key).ok().flatten();
    let online = world.map(|_| Player::online().unwrap_or_default());
    let is_there = move |player: &Player| {
        let place = player.info().ok().map(|info| World(info.world));
        place == world
    };
    online.unwrap_or_default().into_iter().filter(is_there)
}

/// Sends all players of a world to the spawn of the main one.
fn send_to_main(key: Key) -> Result<()> {
    let main = World::find(MAIN)?;
    scheduler::run_on(Owner::World(main.0), 0, move |ctx| {
        let to = ctx.world(main.0).spawn_point()?;
        // The server moves them after this, wherever they are.
        for player in players_in(&key) {
            player.move_to(&to)?;
        }
        Ok(())
    })?;
    Ok(())
}
