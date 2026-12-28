//! Worlds that come and go by themselves. What becomes of them is decided in
//! `soulworlds_core::rest`; here is the clock, and whoever has to know.
//!
//! ```mermaid
//! flowchart LR
//!     leaves["somebody leaves"] --> alarm["one alarm, for the first end"]
//!     alarm --> look["what is to be done"]
//!     visit["somebody wants to go there"] --> look
//!     look --> load["load it"] --> answer["they may go"]
//!     look --> chunks["does anybody hold chunks"] --> unload["unload it"]
//! ```
//!
//! Nothing here runs with the tick, and a world that is only known costs nothing.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::{Owner, Player, World as Level, WorldHandle, raw, scheduler};
use soulkit_server::trouble;
use soulworlds_core::access;
use soulworlds_core::name::Key;
use soulworlds_core::rest::{GRACE, Holder, Rest, Todo};
use soulworlds_core::view::{View, World, WorldNumber};

use crate::opened::number;
use crate::travel::handle;
use crate::usage::{holders, timed};
use crate::works::{Refused, Works};

const TICKS_A_SECOND: f64 = 20.0;

/// Told whether a world is open now, or why not.
type Then = Box<dyn FnOnce(Result<(), Message>) + Send>;

/// Clones share it.
#[derive(Clone)]
pub struct Rests(Arc<Shared>);

struct Shared {
    works: Works,
    state: Mutex<State>,
    /// Whether a look is on its way.
    is_looking: AtomicBool,
    start: Instant,
    /// Seconds a trial has skipped.
    #[cfg(feature = "trial")]
    skipped: std::sync::atomic::AtomicU64,
}

#[derive(Default)]
struct State {
    rest: Rest<Then>,
    /// The number of the alarm that counts, and when it goes off.
    alarm: Option<(u64, Duration)>,
    last: u64,
    /// What the console was told about worlds that had to stay, until they go.
    told: HashMap<Key, Message>,
}

impl fmt::Debug for Rests {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rests").finish_non_exhaustive()
    }
}

/// Keeps a world loaded, or from being unloaded again as soon as it is, until it is dropped.
#[derive(Debug)]
pub struct Hold {
    rests: Rests,
    number: u64,
}

impl Drop for Hold {
    fn drop(&mut self) {
        let (now, mut state) = (self.rests.now(), self.rests.lock());
        state.rest.let_go(self.number, now);
        self.rests.arm(&mut state, &self.rests.view());
    }
}

/// How work on worlds reaches this, which begins it.
#[derive(Clone)]
pub struct Link(Weak<Shared>);

impl Link {
    /// Whether somebody is on the way to a world.
    pub fn is_needed(&self, key: &Key) -> bool {
        let rests = self.0.upgrade().map(Rests);
        rests.is_some_and(|rests| rests.lock().rest.is_held(key, rests.now()))
    }

    /// Work on a world has ended; `refused` is why nothing came of it.
    pub fn ended(&self, key: &Key, refused: Option<&Message>) {
        if let Some(shared) = self.0.upgrade() {
            Rests(shared).ended(key, refused);
        }
    }
}

impl Rests {
    /// Follows the worlds of this work. Only while the plugin loads.
    pub fn new(works: &Works) -> Self {
        let rests = Self(Arc::new(Shared {
            works: works.clone(),
            state: Mutex::default(),
            is_looking: AtomicBool::new(false),
            start: Instant::now(),
            #[cfg(feature = "trial")]
            skipped: std::sync::atomic::AtomicU64::new(0),
        }));
        let link = Link(Arc::downgrade(&rests.0));
        works.link(link.clone());
        works.worlds().follow(move |view| {
            if let Some(shared) = link.0.upgrade() {
                Self(shared).follow(view);
            }
        });
        rests
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> Duration {
        let now = self.0.start.elapsed();
        #[cfg(feature = "trial")]
        let now = now + Duration::from_secs(self.0.skipped.load(Ordering::Relaxed));
        now
    }

    /// Lets so many seconds pass at once, for a trial.
    #[cfg(feature = "trial")]
    pub fn skip(&self, seconds: u64) {
        self.0.skipped.fetch_add(seconds, Ordering::Relaxed);
        // It would go off too late.
        self.lock().alarm = None;
        self.look_soon();
    }

    fn view(&self) -> Arc<View> {
        self.0.works.worlds().view()
    }

    /// Calls back once a world is open, perhaps at once, or with why it does not open. One that rests
    /// is loaded for that.
    pub fn visit(&self, key: Key, then: impl FnOnce(Result<(), Message>) + Send + 'static) {
        if self.view().get(&key).is_some_and(World::is_open) {
            return then(Ok(()));
        }
        self.lock().rest.visit(key, Box::new(then));
        self.look_soon();
    }

    /// Calls back once the spawn of an open world stays where it is, mostly at once.
    pub fn await_spawn(&self, key: &Key, then: impl FnOnce() + Send + 'static) {
        self.0.works.looks().wait(key, then);
    }

    /// Keeps a world until this is dropped.
    pub fn hold(&self, key: Key) -> Hold {
        self.hold_until(key, None)
    }

    /// The same, but for no longer than this.
    pub fn hold_for(&self, key: Key, time: Duration) -> Hold {
        self.hold_until(key, Some(self.now() + time))
    }

    fn hold_until(&self, key: Key, until: Option<Duration>) -> Hold {
        Hold {
            number: self.lock().rest.hold(key, until),
            rests: self.clone(),
        }
    }

    /// The server is taking somebody or something to a world, and nobody says when they are there.
    pub fn expect(&self, key: &Key) {
        self.lock().rest.expect(key, self.now() + GRACE);
    }

    /// Somebody has left a world, or is about to.
    pub fn left(&self, world: WorldHandle) {
        let view = self.view();
        if let Some(world) = view.at(number(world)) {
            let mut state = self.lock();
            state.rest.touch(&world.entry.key, self.now());
            self.arm(&mut state, &view);
        }
    }

    fn follow(&self, view: &View) {
        let mut state = self.lock();
        state.rest.follow(view, self.now());
        self.go_on(state, view);
    }

    fn ended(&self, key: &Key, refused: Option<&Message>) {
        let (now, view) = (self.now(), self.view());
        let mut state = self.lock();
        let is_ours = state.rest.ended(key, refused.is_none(), now);
        let is_there = view.get(key).is_some_and(World::is_open);
        if !is_there {
            state.told.remove(key);
        }
        // Whoever is on the way is reason enough, and nobody has to know.
        let is_strange = is_ours && is_there && !state.rest.is_held(key, now);
        if let Some(why) = refused.filter(|_| is_strange) {
            let line = Message::new("work.rest.refused").arg(access::name(&view, key));
            self.tell_once(&mut state, key, line.arg(why.clone()));
        }
        self.go_on(state, &view);
    }

    /// Looks what is to be done if somebody waits, and otherwise when something is.
    fn go_on(&self, mut state: MutexGuard<'_, State>, view: &View) {
        if state.rest.has_no_visits() {
            self.arm(&mut state, view);
        } else {
            drop(state);
            self.look_soon();
        }
    }

    fn look_soon(&self) {
        if self.0.is_looking.swap(true, Ordering::AcqRel) {
            return;
        }
        let me = self.clone();
        let asked = scheduler::run_async(move || {
            me.0.is_looking.store(false, Ordering::Release);
            me.look();
        });
        if let Err(why) = asked {
            self.0.is_looking.store(false, Ordering::Release);
            trouble::note("looking at worlds that rest", &why);
        }
    }

    /// Has something looked at when the first world may go. An earlier alarm stays: whoever it finds
    /// then has left later than was known.
    fn arm(&self, state: &mut State, view: &View) {
        let Some(end) = state.rest.next_end(view) else {
            return;
        };
        if state.alarm.is_some_and(|(_, at)| at <= end) {
            return;
        }
        state.last += 1;
        let number = state.last;
        let left = end.saturating_sub(self.now()).as_secs_f64() * TICKS_A_SECOND;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a year has fewer ticks, and it is not negative"
        )]
        let ticks = left.ceil() as u64 + 1;
        let me = self.clone();
        let asked = scheduler::run_on(Owner::Background, ticks, move |_| {
            let is_mine = |(own, _): &mut (u64, Duration)| *own == number;
            if me.lock().alarm.take_if(is_mine).is_some() {
                me.look();
            }
            Ok(())
        });
        match asked {
            Ok(_) => state.alarm = Some((number, end)),
            Err(why) => trouble::note("waiting for a world to be empty", &why),
        }
    }

    /// Does what is to be done. Beside the tick only.
    fn look(&self) {
        let view = self.view();
        let positions = OnceCell::new();
        let is_inside = |world: WorldNumber| {
            let all = positions.get_or_init(|| Player::positions().unwrap_or_default());
            all.iter().any(|at| number(at.world) == world)
        };
        let mut state = self.lock();
        let todo = state.rest.next(&view, self.now(), &is_inside);
        self.arm(&mut state, &view);
        drop(state);
        for todo in todo {
            match todo {
                Todo::Answer(then, answer) => then(answer),
                Todo::Load(key) => self.load(&view, &key),
                Todo::Close(key, number) => self.close(&view, key, number),
            }
        }
    }

    fn load(&self, view: &View, key: &Key) {
        let Err(refused) = self.0.works.wake(key, &access::name(view, key)) else {
            return;
        };
        let mut state = self.lock();
        state.rest.ended(key, false, self.now());
        // Whoever has the world says when that is over.
        let Refused::Because(why) = refused else {
            return;
        };
        let waiting = state.rest.turn_away(key);
        drop(state);
        for then in waiting {
            then(Err(why.clone()));
        }
    }

    /// Looks whether nobody holds a chunk of a world, which only its owner knows, and has it unloaded.
    fn close(&self, view: &View, key: Key, number: WorldNumber) {
        let works = &self.0.works;
        if works.is_foreign(&key, number) {
            let mut state = self.lock();
            state.rest.is_foreign(&key);
            drop(state);
            return self.look_soon();
        }
        if works.is_backing_up() || works.is_copying() {
            self.stays(&key);
            return;
        }
        let (me, world, name) = (self.clone(), handle(number), access::name(view, &key));
        let gone = key.clone();
        let asked = scheduler::run_on(Owner::World(world), 0, move |ctx| {
            let mut held = 0_u32;
            // The server lets go of every chunk nobody needs within seconds.
            let holders = timed("admin.usage.count", || {
                raw::chunks::loaded(ctx, world, &mut |_| held += 1)?;
                holders(ctx, Level(world))
            })?;
            scheduler::run_async(move || {
                if held == 0 {
                    if me.0.works.let_rest(&key, &name).is_err() {
                        me.stays(&key);
                    }
                    return;
                }
                // The first time they may only be on their way out.
                if me.stays(&key) > 0 {
                    let line = if holders.is_empty() {
                        Message::new("work.rest.held").arg(name).arg(held)
                    } else {
                        let holders = Message::listed(holders.iter().map(Holder::message));
                        Message::new("work.rest.held-by").arg(name).arg(holders)
                    };
                    me.tell_once(&mut me.lock(), &key, line);
                }
            })?;
            Ok(())
        });
        if let Err(why) = asked {
            trouble::note("looking whether a world is empty", &why);
            self.stays(&gone);
        }
    }

    /// Has a world tried again later; answers how often it has been already.
    fn stays(&self, key: &Key) -> u32 {
        let tried = self.lock().rest.stays(key, self.now());
        // Another one may go instead.
        self.look_soon();
        tried
    }

    /// Tells the console why a world stays, once until it goes.
    fn tell_once(&self, state: &mut State, key: &Key, line: Message) {
        if !state.told.contains_key(key) {
            self.0.works.worlds().tell(Sender::Console, line.clone());
            state.told.insert(key.clone(), line);
        }
    }
}
