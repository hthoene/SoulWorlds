//! What the steps ask of the server. All of it can be called from any thread.

use std::hash::{BuildHasher as _, RandomState};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use soulkit_server::sdk::abi::worlds::{environment, world_create_flag};
use soulkit_server::sdk::{
    Ctx, ErrorCode, NewWorld, Owner, Player, Result, Vec3, World, error, scheduler,
};
use soulkit_server::trouble;
use soulworlds_core::name::Key;
use soulworlds_core::view::View;
use soulworlds_core::work::order::Order;
use soulworlds_core::work::{Ending, Far, Loaded, Opening, Server};
use soulworlds_core::world::{Environment, Identity};

use super::{Copied, Works, lock};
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
        // One that is there keeps its own.
        if !how.is_old {
            new = new.generator_settings(&how.generator_settings);
        }
        if how.has_bonus_chest {
            new = new.bonus_chest();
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
            new = new
                .spawn(Vec3 { x, y, z }, spawn.yaw)
                .spawn_pitch(spawn.pitch);
        }
        let opened = self.ctx.map_or_else(|| new.create(), |ctx| new.open(ctx));
        opened.map(drop).map_err(|why| why.to_string())
    }

    fn unload(&self, key: &Key, is_saved: bool) -> std::result::Result<(), String> {
        let unloaded = World::find(key.as_str()).and_then(|world| world.unload(is_saved));
        unloaded.map_err(|why| why.to_string())
    }

    fn snapshot(&self, key: &Key, to: &Key, speed: u64) -> std::result::Result<bool, String> {
        let copy = &self.works.0.copy;
        // Before the call: the end may be told while it still runs.
        *lock(copy) = Some((to.clone(), None));
        let asked =
            World::find(key.as_str()).and_then(|world| world.snapshot_limited(to.short(), speed));
        let Err(why) = asked else {
            return Ok(true);
        };
        *lock(copy) = None;
        if why.code() == ErrorCode::Unsupported {
            Ok(false)
        } else {
            Err(why.to_string())
        }
    }

    fn far(&self, to: &Key) -> Option<Far> {
        // None is there once the copy is complete, and shortly after that the server says so.
        let far = World::snapshot_progress(to.short()).ok().flatten()?;
        // Before that it saves the world, and nobody knows how much there will be.
        (far.total > 0).then_some(Far {
            done: far.done,
            all: far.total,
        })
    }

    fn copied(&self, to: &Key) -> Option<std::result::Result<(), String>> {
        let is_over = |copy: &mut Copied| copy.0 == *to && copy.1.is_some();
        lock(&self.works.0.copy).take_if(is_over)?.1
    }

    fn is_copying(&self) -> bool {
        self.works.is_copying()
    }

    fn delete(&self, key: &Key) -> std::result::Result<(), String> {
        World::delete(key.short()).map_err(|why| why.to_string())
    }

    fn people(&self, key: &Key) -> Vec<Box<str>> {
        let there = players_in(key).filter_map(|player| player.name().ok());
        there.map(Into::into).collect()
    }

    fn is_needed(&self, key: &Key) -> bool {
        self.works
            .0
            .rest
            .get()
            .is_some_and(|rest| rest.is_needed(key))
    }

    fn send_away(&self, key: &Key) {
        self.works.0.away.note(key);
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

    fn now(&self) -> u64 {
        now()
    }

    fn room(&self, folder: &Path) -> Option<u64> {
        // It may still have to be made.
        room(folder.ancestors().find(|folder| folder.is_dir())?)
    }

    fn draw(&self) -> Identity {
        // The standard library draws its keys from the system. The bits say that it is a random one.
        let half = || u128::from(RandomState::new().hash_one(()));
        let bits = half() << 64 | half();
        Identity(bits & !(0xF000 << 64) & !(0xC000 << 48) | 0x4000 << 64 | 0x8000 << 48)
    }

    fn clock(&self) -> Duration {
        self.works.0.began.elapsed()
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

    fn note_end(&self, order: &Arc<Order>, ending: &Ending) -> io::Result<()> {
        self.works.note_end(order, ending)
    }
}

/// The seconds since 1970.
pub fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

/// The bytes left for us on the disk of a folder.
#[cfg(unix)]
fn room(folder: &Path) -> Option<u64> {
    let disk = rustix::fs::statvfs(folder).ok()?;
    disk.f_bavail.checked_mul(disk.f_frsize)
}

#[cfg(not(unix))]
fn room(_folder: &Path) -> Option<u64> {
    None
}

/// The players in a world.
pub(super) fn players_in(key: &Key) -> impl Iterator<Item = Player> + use<> {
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
