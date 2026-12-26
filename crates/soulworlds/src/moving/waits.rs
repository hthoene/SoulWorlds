//! What can only be done in a world of the original once it is loaded: its spawn, and what its portals
//! are filled with. A portal with purple blocks would lose them if nobody knew.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{fs, io};

use soulkit::files::{self, Problem};
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_server::sdk::{
    BlockState, Ctx, Key as Id, Location, Owner, Result, Vec3, World, scheduler,
};
use soulkit_server::{trouble, worlds};
use soulworlds_core::import::{Old, Waiting};
use soulworlds_core::name::Key;
use soulworlds_core::portal::{Filling, pieces};
use soulworlds_core::view::View;

use crate::opened::find;
use crate::server::key_of;
use crate::spawns::Spawns;
use crate::usage::timed;
use crate::worlds::Worlds;

/// The file, within the folder of imports.
const FILE: &str = "worlds.toml";

/// Clones share it.
#[derive(Clone, Debug)]
pub struct Waits(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    worlds: Worlds,
    spawns: Spawns,
    path: PathBuf,
    waiting: Mutex<Waiting>,
    /// Whoever writes the file has it. Nobody in a tick does.
    writing: Mutex<()>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Waits {
    /// Reads the file, for the start.
    pub fn open(worlds: Worlds, spawns: Spawns, folder: &std::path::Path) -> Self {
        let path = folder.join(FILE);
        let waiting = match fs::read_to_string(&path) {
            Ok(text) => Waiting::read(&text).unwrap_or_else(|why| {
                worlds.log(&[Problem::of(path.display().to_string(), why)]);
                Waiting::default()
            }),
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    worlds.log(&[Problem::failed(path.display().to_string(), &error)]);
                }
                Waiting::default()
            }
        };
        Self(Arc::new(Shared {
            worlds,
            spawns,
            path,
            waiting: Mutex::new(waiting),
            writing: Mutex::default(),
        }))
    }

    /// Notes what an import leaves to be done. It is on the disk when this returns. Beside the tick
    /// only.
    pub fn add(&self, old: &Old, view: &View) -> io::Result<()> {
        lock(&self.0.waiting).add(old, view);
        self.save()?;
        let worlds: Vec<_> = lock(&self.0.waiting).worlds().cloned().collect();
        for key in worlds {
            if let Ok(Some(world)) = find(&key) {
                let me = self.clone();
                let asked = scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
                    me.opened(ctx, world);
                    Ok(())
                });
                note(asked.map(drop));
            }
        }
        Ok(())
    }

    fn save(&self) -> io::Result<()> {
        let _writing = lock(&self.0.writing);
        let waiting = lock(&self.0.waiting).clone();
        if waiting.is_empty() && !self.0.path.exists() {
            return Ok(());
        }
        files::write(&self.0.path, waiting.to_text().as_bytes())
    }

    /// A world is there. On its owner.
    pub fn opened(&self, ctx: &Ctx<'_>, world: World) {
        let view = self.0.worlds.view();
        let Some(key) = key_of(&view, world.0) else {
            return;
        };
        let Some(waits) = lock(&self.0.waiting).get(&key).cloned() else {
            return;
        };
        if let Some(spawn) = waits.spawn {
            let [x, y, z] = spawn.at;
            let to = Location {
                world: world.0,
                pos: Vec3 { x, y, z },
                yaw: spawn.yaw,
                pitch: spawn.pitch,
            };
            match ctx.world(world.0).set_spawn_point(&to) {
                Ok(()) => self.0.spawns.moved(to),
                Err(why) => return note(Err(why)),
            }
        }
        // One more, so that it is not over before all are asked for.
        let left = Arc::new(AtomicUsize::new(waits.portals.len() + 1));
        for name in waits.portals {
            let Some(portal) = view.portals().find(&name) else {
                left.fetch_sub(1, Ordering::AcqRel);
                continue;
            };
            let (area, middle) = (portal.area, middle(&portal.area));
            let (me, key, left) = (self.clone(), key.clone(), Arc::clone(&left));
            let asked = world.request_chunk(middle.x >> 4, middle.z >> 4, false, move |ctx| {
                timed("admin.usage.fill", || me.look(ctx, world, &name, area))?;
                me.is_done(&key, &left);
                Ok(())
            });
            if let Err(why) = asked {
                // It is asked once more when the world opens the next time.
                return note(Err(why));
            }
        }
        self.is_done(&key, &left);
    }

    /// Finds out what a portal is filled with, by the blocks in the chunk in its middle.
    fn look(&self, ctx: &Ctx<'_>, world: World, name: &str, area: BlockBox) -> Result<()> {
        let middle = middle(&area);
        let is_middle = |piece: &BlockBox| {
            let (min, at) = (piece.min(), middle);
            (min.x >> 4, min.y >> 4, min.z >> 4) == (at.x >> 4, at.y >> 4, at.z >> 4)
        };
        let Some(piece) = pieces(area).find(is_middle) else {
            return Ok(());
        };
        let states = ctx.world(world.0).blocks(soulkit_server::sdk::BlockBox {
            min: worlds::sdk_block(piece.min()),
            max: worlds::sdk_block(piece.max()),
        })?;
        let mut kinds = Vec::new();
        for (filling, block) in [
            (Filling::Nether, "minecraft:nether_portal"),
            (Filling::Water, "minecraft:water"),
            (Filling::Lava, "minecraft:lava"),
        ] {
            kinds.push((filling, Id::of(block)?));
        }
        let filling = states.iter().find_map(|state| {
            let kind = BlockState(*state).kind().ok()?;
            let own = kinds.iter().find(|(_, own)| *own == kind);
            own.map(|(filling, _)| *filling)
        });
        if filling.is_some() {
            self.0.worlds.change(|view| {
                view.change_portals(|all| {
                    let now = all.find(name).cloned();
                    if let Some(mut now) = now.filter(|now| now.filling.is_none()) {
                        now.filling = filling;
                        all.set(now);
                    }
                });
            });
        }
        Ok(())
    }

    /// One thing less to do in a world. The last one is written down beside the tick.
    fn is_done(&self, key: &Key, left: &AtomicUsize) {
        if left.fetch_sub(1, Ordering::AcqRel) != 1 {
            return;
        }
        lock(&self.0.waiting).finish(key);
        let me = self.clone();
        let asked = scheduler::run_async(move || {
            if let Err(why) = me.save() {
                trouble::note("writing what is left of an import", &why);
            }
        });
        note(asked.map(drop));
    }
}

fn middle(area: &BlockBox) -> BlockPos {
    let (min, max) = (area.min(), area.max());
    let between = |min: i32, max: i32| min.midpoint(max);
    BlockPos::new(
        between(min.x, max.x),
        between(min.y, max.y),
        between(min.z, max.z),
    )
}

fn note(done: Result<()>) {
    if let Err(why) = done {
        trouble::note("a world that was taken over", &why);
    }
}
