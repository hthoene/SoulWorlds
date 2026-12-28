//! Changes of the sets of many players: noted first, then done for everybody who can be reached, some in
//! each tick, and for all others when they join. See `core::carried::changes`.

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::{OfflinePlayer, Owner, Player, Uuid, World, scheduler};
use soulkit_server::trouble;
use soulworlds_commands::Asker;
use soulworlds_core::carried::changes::{Change, What, Who};
use soulworlds_core::store::Changes;

use super::passing::on_disk;
use super::reach::{Ask, Failed};
use super::{Players, lock};
use crate::works;

/// So many players are changed at a time. For those in the game that is in one tick.
const AT_ONCE: usize = 10;
/// How many ticks lie between two looks whether everything is on the disk.
const SAVED: u64 = 200;
/// After so long somebody wants to know how far it is, and as often from then on.
const TELL: Duration = Duration::from_secs(5);

/// All changes that are noted.
#[derive(Debug)]
pub struct Noted {
    file: Mutex<Changes>,
    all: RwLock<Arc<[Arc<Change>]>>,
    newest: AtomicU64,
}

impl Noted {
    /// Reads them.
    pub fn open(folder: &Path) -> (Self, Vec<Problem>) {
        let (file, problems) = Changes::open(folder);
        let noted = Self {
            all: RwLock::new(Arc::clone(file.all())),
            newest: AtomicU64::new(0),
            file: Mutex::new(file),
        };
        noted.follow(&lock(&noted.file));
        (noted, problems)
    }

    /// The number of the newest one.
    pub fn newest(&self) -> u64 {
        self.newest.load(Ordering::Acquire)
    }

    pub fn all(&self) -> Arc<[Arc<Change>]> {
        Arc::clone(&self.all.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn follow(&self, file: &Changes) {
        let mut all = self.all.write().unwrap_or_else(PoisonError::into_inner);
        *all = Arc::clone(file.all());
        let newest = all.last().map_or(0, |change| change.number);
        drop(all);
        self.newest.store(newest, Ordering::Release);
    }

    fn add(&self, who: Who, what: What, is_fixed: bool) -> io::Result<Arc<Change>> {
        let mut file = lock(&self.file);
        let change = if is_fixed {
            file.add_fixed(what, works::now())?
        } else {
            file.add(who, what, works::now())?
        };
        self.follow(&file);
        Ok(change)
    }

    fn finish(&self, number: u64) -> io::Result<()> {
        let mut file = lock(&self.file);
        file.finish(number)?;
        self.follow(&file);
        Ok(())
    }

    /// The newest one that can be taken back.
    pub fn last(&self) -> Option<Arc<Change>> {
        lock(&self.file).last(works::now()).cloned()
    }
}

/// A change on its way through the players.
struct Round {
    players: Players,
    number: u64,
    /// Whether these are all it concerns.
    is_all: bool,
    /// Who is told of it, if anybody.
    asker: Option<Asker>,
    began: Instant,
    whole: usize,
    state: Mutex<State>,
}

struct State {
    left: Vec<u128>,
    running: usize,
    done: usize,
    /// Who could not be reached, and will have it later.
    later: usize,
    failed: usize,
    told: Instant,
    is_over: bool,
}

impl Players {
    /// Notes a change and does it. When this returns, it will be done, whatever happens. Touches files,
    /// so only beside the tick.
    pub fn change_all(&self, who: Who, what: What, asker: Asker) -> Result<(), Message> {
        let change = self.note(who, what, false)?;
        self.begin_round(&change, Some(asker));
        Ok(())
    }

    /// Notes a copy that belongs to a change of groups, for everybody. It is not done yet.
    pub fn note_copy(&self, what: What) -> Result<(), Message> {
        self.note(Who::All, what, true).map(drop)
    }

    /// Has everybody in the game have what is noted, without a word.
    pub fn catch_all_up(&self) {
        if let Some(newest) = self.0.changes().last().filter(|one| one.is_fixed) {
            self.begin_round(newest, None);
        }
    }

    /// The newest change that can be taken back. Beside the tick only.
    pub fn last_change(&self) -> Option<Arc<Change>> {
        self.0.noted.last()
    }

    fn note(&self, who: Who, what: What, is_fixed: bool) -> Result<Arc<Change>, Message> {
        self.0.noted.add(who, what, is_fixed).map_err(|why| {
            if why.kind() == io::ErrorKind::InvalidData {
                Message::new("inventory.changes.is-closed")
            } else {
                Message::new("inventory.changes.not-noted").arg(why.to_string())
            }
        })
    }

    /// Changes that were not done for everybody when the server stopped go on.
    pub fn go_on_changing(&self) {
        for change in self.0.changes().iter() {
            if change.who != Who::All && !change.is_done {
                self.begin_round(change, Some(Sender::Console.into()));
            }
        }
    }

    /// Does it for everybody who can be reached.
    fn begin_round(&self, change: &Arc<Change>, asker: Option<Asker>) {
        let (mut left, is_all) = match &change.who {
            Who::These(players) => (players.clone(), true),
            Who::All => {
                let here = Player::online().unwrap_or_default().into_iter();
                (here.map(|player| player.uuid().to_u128()).collect(), false)
            }
        };
        left.reverse();
        let now = Instant::now();
        let whole = left.len();
        let round = Arc::new(Round {
            players: self.clone(),
            number: change.number,
            is_all,
            asker,
            began: now,
            whole,
            state: Mutex::new(State {
                left,
                running: 0,
                done: 0,
                later: 0,
                failed: 0,
                told: now,
                is_over: false,
            }),
        });
        round.go_on();
    }

    /// Gives everybody in these worlds what belongs there now, some in each tick.
    pub fn dress_again(&self, worlds: &[World]) {
        let here = Player::positions().unwrap_or_default().into_iter();
        let here = here.filter(|at| worlds.iter().any(|world| world.0 == at.world));
        for (at, player) in here.enumerate() {
            let (me, player) = (self.clone(), player.player);
            let delay = u64::try_from(at / AT_ONCE).unwrap_or(0);
            let asked = scheduler::run_on(Owner::of_entity(player), delay, move |ctx| {
                let here = ctx.entity(player).location()?.world;
                me.came(ctx, player, World(here));
                Ok(())
            });
            if let Err(why) = asked {
                trouble::note("the inventories of a world", &why);
            }
        }
    }
}

impl Round {
    fn go_on(self: &Arc<Self>) {
        loop {
            let mut state = lock(&self.state);
            if state.running >= AT_ONCE {
                return;
            }
            let Some(player) = state.left.pop() else {
                let is_last = state.running == 0 && !state.is_over;
                state.is_over |= is_last;
                drop(state);
                if is_last {
                    self.end();
                }
                return;
            };
            state.running += 1;
            drop(state);
            let me = Arc::clone(self);
            self.players.reach(player, Ask::CatchUp, move |_, result| {
                me.one(result.as_ref().err());
            });
        }
    }

    /// Somebody has it, or not.
    fn one(self: &Arc<Self>, failed: Option<&Failed>) {
        let mut state = lock(&self.state);
        state.running -= 1;
        match failed {
            // Who was never here has nothing.
            None | Some(Failed::Unknown) => state.done += 1,
            Some(Failed::Busy) => state.later += 1,
            Some(Failed::Refused(_)) => state.failed += 1,
            Some(Failed::Over) => {
                // It goes on after the start.
                state.left.clear();
                state.is_over = true;
                return;
            }
        }
        let is_time = state.told.elapsed() > TELL;
        if is_time {
            state.told = Instant::now();
        }
        let done = state.done;
        drop(state);
        if is_time {
            let line = Message::new("inventory.changes.progress");
            let line = line.arg(done).arg(self.whole);
            self.tell(line);
        }
        self.go_on();
    }

    fn tell(&self, line: Message) {
        if let Some(asker) = &self.asker {
            self.players.0.worlds.tell(asker, line);
        }
    }

    fn end(self: &Arc<Self>) {
        let state = lock(&self.state);
        let (done, later, failed) = (state.done, state.later, state.failed);
        drop(state);
        if self.whole > 0 || !self.is_all {
            let took = self.began.elapsed().as_secs_f64();
            let line = Message::new(if self.is_all {
                "inventory.changes.done"
            } else {
                "inventory.changes.done-here"
            });
            let line = line.arg(done).arg(Message::decimal(took, 1));
            self.tell(line);
        }
        if later + failed > 0 {
            let line = Message::new("inventory.changes.later").arg(later + failed);
            let tone = if failed > 0 { Tone::Error } else { Tone::Plain };
            self.tell(line.tone(tone));
            return;
        }
        if self.is_all {
            self.players.finish_later(self.number);
        }
    }
}

impl Players {
    /// A change is over once what it has made of everybody is on the disk. Until then it would have to
    /// be done again after a crash.
    fn finish_later(&self, number: u64) {
        let me = self.clone();
        let asked = scheduler::run_on(Owner::Background, SAVED, move |_| {
            scheduler::run_async(move || me.finish(number)).map(drop)
        });
        if let Err(why) = asked {
            // They have it, so doing it again after the next start changes nothing.
            trouble::note("the list of changes", &why);
        }
    }

    fn finish(&self, number: u64) {
        let all = self.0.changes();
        let change = all.iter().find(|change| change.number == number);
        let Some(Who::These(players)) = change.map(|change| &change.who) else {
            return;
        };
        let is_over = |player: &u128| {
            // Whoever was never here has nothing.
            !matches!(
                OfflinePlayer::of(Uuid::from_u128(*player)).has_played(),
                Ok(true)
            ) || on_disk(*player).is_some_and(|record| record.done() >= number)
        };
        if !players.iter().all(is_over) {
            return self.finish_later(number);
        }
        if let Err(why) = self.0.noted.finish(number) {
            trouble::note("the list of changes", &why);
        }
    }
}
