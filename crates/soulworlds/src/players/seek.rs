//! A place where somebody can stand, looked for before they are there.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use soulkit::place::{Search, Wish, find};
use soulkit_server::sdk::{ChunkHold, Ctx, Location, Vec3, World};
use soulkit_server::travel::Land;
use soulkit_server::{trouble, worlds};

/// Told the place, or that there is none.
type Then = Box<dyn FnOnce(Option<Location>) + Send>;

/// Looks for the nearest place to `at` as soon as its chunks are there, and tells it on the owner of
/// that world. Without a height it is on top. `then` is dropped if the server lets none of them come.
pub fn seek(
    at: Location,
    has_height: bool,
    search: Search,
    then: impl FnOnce(Option<Location>) + Send + 'static,
) {
    let (world, block, reach) = (World(at.world), worlds::block(at.pos), search.reach());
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
                one.look(ctx, at, has_height, search);
            }
            Ok(())
        });
        match held {
            Ok(chunk) => asked.keep(chunk),
            Err(why) => return trouble::note("looking for a safe place", &why),
        }
    }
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

    fn look(&self, ctx: &Ctx<'_>, at: Location, has_height: bool, search: Search) {
        let then = self
            .then
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(then) = then {
            then(place(ctx, at, has_height, search));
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
