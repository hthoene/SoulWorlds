//! The spawn of a new world, moved to where one can stand.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use soulkit::place::{Footing, Search, Wish, find};
use soulkit::pos::BlockPos;
use soulkit_server::sdk::{Ctx, Location, Owner, Result, Vec3, World, info, scheduler};
use soulkit_server::travel::Land;
use soulkit_server::{trouble, worlds};
use soulworlds_core::name::Key;
use soulworlds_core::view::View;
use soulworlds_core::world::Environment;

use super::lock;
use crate::opened;

/// Around the chunk of the spawn, as many as the widest search needs.
const AROUND: [i32; 3] = [-1, 0, 1];
const WIDEST: Search = Search {
    across: Search::MOST_ACROSS,
    up_down: u32::MAX,
    footing: Footing::Safe,
};

/// Called once the spawn of a world stays where it is.
type Then = Box<dyn FnOnce() + Send>;

/// The worlds whose spawn is being looked at, and who waits for that. Clones share them.
#[derive(Clone, Default)]
pub struct Looks(Arc<Mutex<HashMap<Key, Look>>>);

#[derive(Default)]
struct Look {
    /// A world made anew right after it was made is looked at twice.
    running: usize,
    waiting: Vec<Then>,
}

/// One look, until it is dropped: so it ends as well when the server lets go of what it was asked,
/// because the world goes.
struct Looking {
    looks: Looks,
    key: Key,
}

impl fmt::Debug for Looks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(lock(&self.0).keys()).finish()
    }
}

impl Looks {
    fn begin(&self, key: &Key) -> Looking {
        lock(&self.0).entry(key.clone()).or_default().running += 1;
        Looking {
            looks: self.clone(),
            key: key.clone(),
        }
    }

    /// Calls back once the spawn of a world stays where it is, mostly at once.
    pub fn wait(&self, key: &Key, then: impl FnOnce() + Send + 'static) {
        if let Some(look) = lock(&self.0).get_mut(key) {
            look.waiting.push(Box::new(then));
            return;
        }
        then();
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        let mut all = lock(&self.looks.0);
        let Some(look) = all.get_mut(&self.key) else {
            return;
        };
        look.running -= 1;
        if look.running > 0 {
            return;
        }
        let over = all.remove(&self.key);
        drop(all);
        for then in over.into_iter().flat_map(|look| look.waiting) {
            then();
        }
    }
}

/// Moves the spawn of an open world to the nearest safe place, unless it is safe or the world wants
/// it left alone. Only journeys wait for it: chunks are loaded beside the tick, and those around only
/// if the spawn is not safe.
pub fn adjust(looks: &Looks, view: &View, key: &Key) {
    let Some(known) = view.get(key) else {
        return;
    };
    if !known.entry.properties.respawn.adjust_spawn {
        return;
    }
    let is_open_above = known.entry.environment != Environment::Nether;
    let asked = opened::find(key).and_then(|world| match world {
        Some(world) => look(world, is_open_above, looks.begin(key)),
        None => Ok(()),
    });
    if let Err(why) = asked {
        trouble::note("looking at the spawn of a new world", &why);
    }
}

fn look(world: World, is_open_above: bool, looking: Looking) -> Result<()> {
    // Only the world itself knows its spawn.
    scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
        let spawn = ctx.world(world.0).spawn_point()?;
        let at = worlds::block(spawn.pos);
        world.request_chunk(at.x >> 4, at.z >> 4, true, move |ctx| {
            if has_gone(ctx, world, at) {
                return Ok(());
            }
            let here = Search {
                across: 0,
                up_down: 0,
                ..WIDEST
            };
            if find(&Land::new(ctx, world), wish(at, true), here).is_some() {
                return Ok(());
            }
            search(world, spawn, at, is_open_above, looking)
        })
    })?;
    Ok(())
}

/// Whether the world is being unloaded: its chunks do not come then, and nothing can be told.
fn has_gone(ctx: &Ctx<'_>, world: World, at: BlockPos) -> bool {
    let is_there = ctx.world(world.0).is_chunk_loaded(at.x >> 4, at.z >> 4);
    if is_there.unwrap_or(false) {
        return false;
    }
    if let Ok(name) = world.dimension() {
        info!("{name} goes before its spawn was looked at, so that stays where it is");
    }
    true
}

fn wish(at: BlockPos, has_height: bool) -> Wish {
    Wish {
        x: at.x,
        y: has_height.then_some(at.y),
        z: at.z,
    }
}

/// Once all chunks around are there.
fn search(
    world: World,
    spawn: Location,
    at: BlockPos,
    is_open_above: bool,
    looking: Looking,
) -> Result<()> {
    let looking = Arc::new(looking);
    let left = Arc::new(AtomicUsize::new(AROUND.len() * AROUND.len()));
    let holds = Arc::new(Mutex::new(Vec::new()));
    for [x, z] in AROUND.into_iter().flat_map(|x| AROUND.map(|z| [x, z])) {
        let (left, held) = (Arc::clone(&left), Arc::clone(&holds));
        let looking = Arc::clone(&looking);
        let hold = world.hold_chunk((at.x >> 4) + x, (at.z >> 4) + z, true, move |ctx| {
            if left.fetch_sub(1, Ordering::AcqRel) == 1 {
                let moved = put(ctx, world, spawn, at, is_open_above);
                lock(&held).clear();
                drop(looking);
                return moved;
            }
            Ok(())
        })?;
        lock(&holds).push(hold);
    }
    Ok(())
}

fn put(
    ctx: &Ctx<'_>,
    world: World,
    spawn: Location,
    at: BlockPos,
    is_open_above: bool,
) -> Result<()> {
    if has_gone(ctx, world, at) {
        return Ok(());
    }
    let land = Land::new(ctx, world);
    let name = world.dimension()?;
    // Under the sky first, for the nearest place may be in a cave.
    let above = is_open_above.then(|| find(&land, wish(at, false), WIDEST));
    let Some(found) = above
        .flatten()
        .or_else(|| find(&land, wish(at, true), WIDEST))
    else {
        info!("the spawn of {name} is not safe, and there is no safe place near it");
        return Ok(());
    };
    let middle = |at: i32| f64::from(at) + 0.5;
    let pos = Vec3 {
        x: middle(found.x),
        y: found.y.into(),
        z: middle(found.z),
    };
    ctx.world(world.0)
        .set_spawn_point(&Location { pos, ..spawn })?;
    info!(
        "the spawn of {name} was not safe and is at {}, {}, {} now",
        found.x, found.y, found.z
    );
    Ok(())
}
