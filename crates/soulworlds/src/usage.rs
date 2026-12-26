//! What the loaded worlds take, and how long SoulWorlds has held up a tick.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit_server::sdk::{Key as Id, Owner, Player, Result, World, raw, scheduler};
use soulkit_server::trouble;
use soulworlds_commands::{Counted, ShowUsage, Usage, Use};
use soulworlds_core::name::Key;

use crate::opened::About;
use crate::works::Works;

/// How long the sizes of all worlds together are looked up.
const WEIGHING: Duration = Duration::from_secs(2);

/// The longest time in µs, so that nearly every measurement ends with one comparison.
static LONGEST: AtomicU32 = AtomicU32::new(0);
static WHAT: Mutex<(Duration, &str)> = Mutex::new((Duration::ZERO, ""));

/// Does something the tick waits for and notes how long that took. `what` is the text that says what
/// it is for.
pub fn timed<R>(what: &'static str, act: impl FnOnce() -> R) -> R {
    let began = Instant::now();
    let result = act();
    let took = began.elapsed();
    let micros = u32::try_from(took.as_micros()).unwrap_or(u32::MAX);
    if LONGEST.fetch_max(micros, Ordering::Relaxed) < micros {
        let mut longest = WHAT.lock().unwrap_or_else(PoisonError::into_inner);
        if longest.0 < took {
            *longest = (took, what);
        }
    }
    result
}

fn longest() -> Option<(Duration, &'static str)> {
    let longest = *WHAT.lock().unwrap_or_else(PoisonError::into_inner);
    Some(longest).filter(|(_, what)| !what.is_empty())
}

/// What is known so far. The last world that lets go of it has it told.
struct Gathering {
    works: Works,
    asker: Sender,
    show: Mutex<Option<ShowUsage>>,
    worlds: Mutex<Vec<Use>>,
}

impl Drop for Gathering {
    fn drop(&mut self) {
        let worlds = std::mem::take(
            self.worlds
                .get_mut()
                .unwrap_or_else(PoisonError::into_inner),
        );
        let show = self.show.get_mut().unwrap_or_else(PoisonError::into_inner);
        let Some(show) = show.take() else {
            return;
        };
        let (works, asker) = (self.works.clone(), self.asker);
        let asked = scheduler::run_async(move || tell(&works, worlds, show, asker));
        if let Err(why) = asked {
            trouble::note("counting what worlds take", &why);
        }
    }
}

/// Asks each loaded world on its own owner.
pub fn gather(works: &Works, show: ShowUsage, asker: Sender) {
    let all = Arc::new(Gathering {
        works: works.clone(),
        asker,
        show: Mutex::new(Some(show)),
        worlds: Mutex::default(),
    });
    let players = Player::positions().unwrap_or_default();
    for world in World::all().unwrap_or_default() {
        let is_loaded = About::of(world).is_ok_and(|about| about.is_loaded);
        let key = world.dimension().ok().and_then(|id| Key::parse(&id));
        let Some(key) = key.filter(|_| is_loaded) else {
            continue;
        };
        let inside = players.iter().filter(|at| World(at.world) == world).count();
        let mine = Arc::clone(&all);
        let asked = scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
            let (chunks, beings) = timed("admin.usage.count", || -> Result<_> {
                let mut chunks = 0;
                raw::chunks::loaded(ctx, world.0, &mut |_| chunks += 1)?;
                // Without room for them it says only how many there are.
                let beings = raw::entities::all_into(ctx, world.0, Id::NONE.raw(), &mut [])?;
                Ok((chunks, beings))
            })?;
            let one = Use {
                world: key,
                players: u32::try_from(inside).unwrap_or(u32::MAX),
                chunks,
                beings,
                bytes: Counted::default(),
            };
            let mut worlds = mine.worlds.lock().unwrap_or_else(PoisonError::into_inner);
            worlds.push(one);
            Ok(())
        });
        if let Err(why) = asked {
            // It has just gone.
            trouble::note("counting what a world takes", &why);
        }
    }
}

/// Touches files.
fn tell(works: &Works, mut worlds: Vec<Use>, show: ShowUsage, asker: Sender) {
    let began = Instant::now();
    for one in &mut worlds {
        let (number, is_all) = works.weigh(&one.world, &|| began.elapsed() > WEIGHING);
        one.bytes = Counted { number, is_all };
    }
    let longest = longest();
    for line in show(Usage { worlds, longest }) {
        works.worlds().tell(asker, line);
    }
}
