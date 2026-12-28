//! A place where somebody can stand, looked for before they are there.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use soulkit::place::{Search, Wish, find};
use soulkit_server::sdk::{ChunkHold, Ctx, ErrorCode, Location, Result, Vec3, World};
use soulkit_server::travel::Land;
use soulkit_server::{trouble, worlds};

/// Done once, on the owner of the world.
type Then = Box<dyn FnOnce(&Ctx<'_>) + Send>;

/// Looks for the nearest place to `at` as soon as its chunks are there, and tells it on the owner of
/// that world. Without a height it is on top. `then` is dropped if the server lets none of them come.
pub fn seek(
    at: Location,
    has_height: bool,
    search: Search,
    then: impl FnOnce(Option<Location>) + Send + 'static,
) {
    let look = move |ctx: &Ctx<'_>| then(place(ctx, at, has_height, search));
    if let Err(why) = once_there(at, search.reach(), look) {
        trouble::note("looking for a safe place", &why);
    }
}

/// How far the server looks around a bed or anchor.
const AROUND_BED: i32 = 2;

/// Looks whether somebody can still respawn at the bed or respawn anchor in this block, as soon as its
/// chunks are there, and tells it on the owner of that world. `then` is dropped like that of [`seek`].
pub fn seek_bed(at: Location, then: impl FnOnce(bool) + Send + 'static) {
    let look = move |ctx: &Ctx<'_>| {
        let found = ctx.world(at.world).respawn_position_loaded(&at, false);
        then(match found {
            Ok(_) => true,
            Err(why) if why.code() == ErrorCode::NotFound => false,
            Err(why) => {
                // The place is looked for as if it was there.
                trouble::note("looking for a bed", &why);
                true
            }
        });
    };
    if let Err(why) = once_there(at, AROUND_BED, look) {
        trouble::note("looking for a bed", &why);
    }
}

/// Does something as soon as all chunks so near are loaded.
fn once_there(
    at: Location,
    reach: i32,
    then: impl FnOnce(&Ctx<'_>) + Send + 'static,
) -> Result<()> {
    let (world, block) = (World(at.world), worlds::block(at.pos));
    let span = |at: i32| (at.saturating_sub(reach) >> 4)..=(at.saturating_add(reach) >> 4);
    let chunks: Vec<_> = span(block.x)
        .flat_map(|x| span(block.z).map(move |z| (x, z)))
        .collect();
    let asked = Arc::new(Asked {
        missing: AtomicUsize::new(chunks.len()),
        chunks: Mutex::default(),
        then: Mutex::new(Some(Box::new(then))),
    });
    for (x, z) in chunks {
        let one = Arc::clone(&asked);
        let held = world.hold_chunk(x, z, true, move |ctx| {
            if one.missing.fetch_sub(1, Ordering::AcqRel) == 1 {
                one.look(ctx);
            }
            Ok(())
        });
        asked.keep(held?);
    }
    Ok(())
}

struct Asked {
    missing: AtomicUsize,
    /// They stay until the last one is there.
    chunks: Mutex<Vec<ChunkHold>>,
    then: Mutex<Option<Then>>,
}

impl Asked {
    fn keep(&self, chunk: ChunkHold) {
        let chunks = self.chunks.lock();
        chunks.unwrap_or_else(PoisonError::into_inner).push(chunk);
    }

    fn look(&self, ctx: &Ctx<'_>) {
        let then = self.then.lock();
        let then = then.unwrap_or_else(PoisonError::into_inner).take();
        if let Some(then) = then {
            then(ctx);
        }
    }
}

fn place(ctx: &Ctx<'_>, at: Location, has_height: bool, search: Search) -> Option<Location> {
    let wished = worlds::block(at.pos);
    let wish = Wish {
        x: wished.x,
        y: has_height.then_some(wished.y),
        z: wished.z,
    };
    let found = find(&Land::new(ctx, World(at.world)), wish, search)?;
    let middle = |at: i32| f64::from(at) + 0.5;
    let pos = if has_height && found == wished {
        at.pos
    } else {
        Vec3 {
            x: middle(found.x),
            y: found.y.into(),
            z: middle(found.z),
        }
    };
    Some(Location { pos, ..at })
}
