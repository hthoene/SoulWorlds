//! Kept worlds whose time is over, and folders nobody needs any more.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::folders::{RealDisk, Work};
use soulkit_server::sdk::{Owner, error, scheduler};
use soulkit_server::trouble;
use soulworlds_core::work::{Purge, Turns};

use super::{Listener, Waiting, Works, lock};
use crate::works::now;

/// How long files are deleted at a stretch.
const SLICE: Duration = Duration::from_millis(100);
/// Ticks between two looks whether a backup is over.
const BACKUP: u64 = 20;
const TICKS_A_SECOND: u64 = 20;
/// The longest time between two looks at the kept worlds, in seconds.
const LOOK: u64 = 60 * 60;
/// When one that could not go is tried again.
const TRY: u64 = 10 * 60;

/// What is on its way.
#[derive(Debug, Default)]
pub struct Cleaning {
    is_sweeping: AtomicBool,
    /// Whether something new has come since the last look.
    is_wanted: AtomicBool,
    /// What could not be deleted. It comes again at the next start.
    tried: Mutex<Vec<PathBuf>>,
    /// Which of the looks at the kept worlds counts: the last one that was asked for.
    look: AtomicU64,
}

impl Cleaning {
    /// Tries everything again.
    pub fn forget_tries(&self) {
        lock(&self.tried).clear();
    }
}

impl Works {
    /// Deletes the folders nobody needs any more, piece by piece beside the tick.
    pub(super) fn sweep(&self) {
        let cleaning = &self.0.cleaning;
        cleaning.is_wanted.store(true, Ordering::Release);
        if !cleaning.is_sweeping.swap(true, Ordering::AcqRel) {
            self.sweep_on(None, 0);
        }
    }

    fn sweep_on(&self, work: Option<(PathBuf, Work)>, ticks: u64) {
        let works = self.clone();
        let asked = scheduler::run_on(Owner::Background, ticks, move |_| {
            works.sweep_a_while(work);
            Ok(())
        });
        // Otherwise the server is stopping, and the next start goes on.
        if asked.is_err() {
            self.0.cleaning.is_sweeping.store(false, Ordering::Release);
        }
    }

    fn sweep_a_while(&self, mut work: Option<(PathBuf, Work)>) {
        let cleaning = &self.0.cleaning;
        if self.0.is_backing_up.load(Ordering::Relaxed) {
            return self.sweep_on(work, BACKUP);
        }
        let began = Instant::now();
        while began.elapsed() < SLICE {
            if work.is_none() {
                cleaning.is_wanted.store(false, Ordering::Release);
                let tried = lock(&cleaning.tried).clone();
                work = self.with(None, |around| around.going(&tried));
            }
            let Some((path, one)) = &mut work else {
                cleaning.is_sweeping.store(false, Ordering::Release);
                // Something may have come between the look and this.
                if cleaning.is_wanted.load(Ordering::Acquire) {
                    self.sweep();
                }
                return;
            };
            match one.go_on(&RealDisk) {
                Ok(Some(_)) => {}
                Ok(None) => work = None,
                Err(why) => {
                    error!("{} stays until the next start: {why}", path.display());
                    lock(&cleaning.tried).push(path.clone());
                    work = None;
                }
            }
        }
        self.sweep_on(work, 1);
    }

    /// Lets the kept worlds go whose time is over or that take too much space, and looks again when
    /// the next one may have to go.
    pub(super) fn look_at_kept(&self) {
        let look = self.0.cleaning.look.fetch_add(1, Ordering::Relaxed) + 1;
        let view = self.0.worlds.view();
        // It is not in force as long as nobody can read which worlds there are.
        if view.is_closed {
            return;
        }
        let (limits, now) = (&view.settings.deleted_worlds, now());
        let over = view.kept.over(limits, now);
        let next = if over.is_empty() {
            let next = view.kept.next_end(limits, now);
            next.map(|next| next.min(LOOK) + 1)
        } else {
            Some(TRY)
        };
        for kept in over.iter().filter_map(|&number| view.kept.find(number)) {
            let Some(purge) = Purge::new(kept) else {
                continue;
            };
            let what = Waiting {
                operation: Box::new(purge),
                asker: Listener::Somebody(Sender::Console.into()),
                resumed: None,
                order: None,
            };
            // Whoever has it already restores it or lets it go.
            let _ = self.add(what, Turns::AtLast);
        }
        self.go_on(None);
        let Some(next) = next else {
            return;
        };
        let works = self.clone();
        let asked = scheduler::run_on(Owner::Background, next * TICKS_A_SECOND, move |_| {
            if works.0.cleaning.look.load(Ordering::Relaxed) == look {
                works.look_at_kept();
            }
            Ok(())
        });
        if let Err(why) = asked {
            trouble::note("looking at kept worlds", &why);
        }
    }
}
