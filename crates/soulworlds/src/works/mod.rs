//! Work on worlds: takes operations, begins them when it is their turn and does their steps beside
//! the tick. What they do is decided in `soulworlds_core::work`.

mod away;
mod clean;
mod ground;
mod resting;
mod server;

use std::collections::HashMap;
use std::fmt;
use std::hash::{BuildHasher as _, RandomState};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::folders::RealDisk;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::{
    Ctx, Location, Owner, Player, Result, Uuid, Vec3, World, error, scheduler,
};
use soulkit_server::trouble;
use soulworlds_commands::Asker;
use soulworlds_core::import::{Grounds, Old};
use soulworlds_core::kept::number_of;
use soulworlds_core::name::Key;
use soulworlds_core::outside::{Deed, What, World as Named};
use soulworlds_core::settings::Settings;
use soulworlds_core::store::{Configured, Files, Renewed};
use soulworlds_core::view::{Status, View, Why, WorldNumber};
use soulworlds_core::work::order::{How, Order};
use soulworlds_core::work::start::{arrive, cannot_load, loads};
use soulworlds_core::work::{
    After, Around, Busy, Ending, Operation, Places, Queue, Run, Spawn, Turn, Turns, check, intent,
};

use crate::folders;
use crate::offer::{FOLLOWING, PATIENCE, player};
use crate::opened::{self, About};
use crate::orders::Orders;
use crate::rest::Link;
use crate::usage::timed;
use crate::worlds::Worlds;
use away::Away;
use clean::Cleaning;
use ground::Looks;

pub use resting::Refused;
pub use server::now;

/// So many ticks later the end of an order is written another time if it did not work.
const NOTING: u64 = 100;

/// The operations on worlds. Clones share them.
#[derive(Clone)]
pub struct Works(Arc<Shared>);

struct Shared {
    worlds: Worlds,
    /// Known from the start of the plugin on.
    places: OnceLock<Places>,
    queue: Mutex<Queue<Waiting>>,
    /// Why the server could not do what an operation has asked for, until its next turn.
    refused: Mutex<HashMap<Key, Message>>,
    /// The spawns of worlds that are being made, which get their pitch as soon as the world is open:
    /// the server takes none with a new one.
    spawns: Mutex<HashMap<Key, Spawn>>,
    /// The worlds the server's own settings name.
    configured: Mutex<Vec<Key>>,
    is_backing_up: AtomicBool,
    /// The number of the next intent.
    next: AtomicU64,
    began: Instant,
    /// The players who were sent out of a world.
    away: Away,
    cleaning: Cleaning,
    /// The spawns that are being looked at.
    looks: Looks,
    /// Who looks after worlds that come and go by themselves.
    rest: OnceLock<Link>,
    /// Loaded worlds that somebody else has opened.
    foreign: Mutex<Vec<Key>>,
    /// What plugins and pages have ordered.
    orders: Orders,
}

impl fmt::Debug for Works {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Works")
            .field("queue", &self.0.queue)
            .finish_non_exhaustive()
    }
}

/// An operation that waits for its turn.
#[derive(Debug)]
struct Waiting {
    operation: Box<dyn Operation>,
    asker: Listener,
    /// The number of its intent, if an earlier run of the server has begun it.
    resumed: Option<u64>,
    /// Whose order it is, if a plugin or a page has given it.
    order: Option<Arc<Order>>,
}

/// Who wants to know how it ends.
#[derive(Clone, Debug)]
enum Listener {
    /// Somebody has typed it.
    Somebody(Asker),
    /// Somebody has ordered it through a plugin or a page. They hear of it there.
    Order(Asker),
    /// The start loads it, so only what goes wrong is worth a line.
    Start,
    /// A visitor waits for the world, and the same holds.
    Visitor,
    /// The world goes because nobody is in it. Whoever looks after that knows what is worth a line.
    Rest,
}

impl Listener {
    const fn player(&self) -> Option<u128> {
        match self {
            Self::Somebody(asker) | Self::Order(asker) => player(asker.sender),
            Self::Start | Self::Visitor | Self::Rest => None,
        }
    }

    /// Whether somebody wants it, and not SoulWorlds by itself.
    const fn is_somebody(&self) -> bool {
        matches!(self, Self::Somebody(_) | Self::Order(_))
    }
}

/// An operation on its way.
#[derive(Debug)]
struct Job {
    run: Run,
    asker: Listener,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    // What is behind these locks is whole after every line.
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a world is called in answers, also one that is only kept.
fn name_of(view: &View, key: &Key) -> String {
    if let Some(number) = number_of(key) {
        return format!("#{number}");
    }
    let world = view.get(key);
    world.map_or_else(
        || key.short().to_owned(),
        |world| world.entry.name.to_string(),
    )
}

impl Works {
    /// None yet. They begin once the plugin has [started](Self::start).
    pub fn new(worlds: Worlds) -> Self {
        Self(Arc::new(Shared {
            worlds,
            places: OnceLock::new(),
            queue: Mutex::default(),
            refused: Mutex::default(),
            spawns: Mutex::default(),
            configured: Mutex::default(),
            is_backing_up: AtomicBool::new(false),
            next: AtomicU64::new(1),
            began: Instant::now(),
            away: Away::default(),
            cleaning: Cleaning::default(),
            looks: Looks::default(),
            rest: OnceLock::new(),
            foreign: Mutex::default(),
            orders: Orders::default(),
        }))
    }

    /// The worlds they are about.
    pub fn worlds(&self) -> &Worlds {
        &self.0.worlds
    }

    /// The spawns that are being looked at.
    pub fn looks(&self) -> &Looks {
        &self.0.looks
    }

    /// What plugins and pages have ordered.
    pub fn orders(&self) -> &Orders {
        &self.0.orders
    }

    /// Takes an operation, or says why it cannot be done. The answer comes to whoever asks, or to
    /// whoever has given the order.
    pub fn ask(
        &self,
        operation: Box<dyn Operation>,
        asker: Asker,
        order: Option<Arc<Order>>,
    ) -> std::result::Result<(), Message> {
        let view = self.0.worlds.view();
        check(&*operation, &view)?;
        let keys = operation.keys();
        let what = Waiting {
            operation,
            asker: if order.is_some() {
                Listener::Order(asker)
            } else {
                Listener::Somebody(asker)
            },
            resumed: None,
            order,
        };
        self.add(what, Turns::Asked).map_err(|busy| {
            let queue = lock(&self.0.queue);
            let taken = keys.iter().find(|key| queue.has(key));
            busy.message(&taken.map_or_else(String::new, |key| name_of(&view, key)))
        })?;
        self.go_on(None);
        Ok(())
    }

    /// The bytes of a world, and whether that is all. Touches files until `is_late` says to stop.
    pub fn weigh(&self, key: &Key, is_late: &dyn Fn() -> bool) -> (u64, bool) {
        self.with(None, |around| around.weigh(key, is_late))
    }

    /// The folder of a world; `None` if there is none. Touches files.
    pub fn folder_of(&self, key: &Key) -> Option<PathBuf> {
        self.with(None, |around| around.folder(key))
    }

    /// What lies where the worlds of the original should be. Touches files.
    pub fn look_at(&self, old: &Old) -> Grounds {
        self.with(None, |around| old.look(around))
    }

    /// What the folder of the main world is called.
    pub fn level_name(&self) -> String {
        let level = self
            .0
            .places
            .get()
            .and_then(|places| places.level.file_name());
        level.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }

    /// Loads the worlds that have become known and shall be loaded.
    pub fn look_again(&self) {
        self.look_around(None);
    }

    /// Settings somebody has changed on a page count from now on.
    pub fn follow_settings(&self) {
        self.0.worlds.use_settings();
        // Kept worlds may have to go sooner now, and others may be loaded.
        self.look_at_kept();
    }

    /// A seed for a new world, for one nobody has chosen.
    pub fn draw_seed() -> i64 {
        // The standard library draws its keys from the system.
        RandomState::new().hash_one(()).cast_signed()
    }

    /// Goes on with what an earlier run has left, takes in the worlds that are there and loads
    /// those that shall be loaded; if so set, before anybody can join.
    pub fn start(&self, ctx: &Ctx<'_>) -> Result<()> {
        let places = folders::places()?;
        // First of all, because nobody else may touch their worlds.
        let left = intent::left(&RealDisk, &places);
        self.0.worlds.log(&left.problems);
        let problems = self.0.orders.read(&places, left.orders.values());
        self.0.worlds.log(&problems);
        // The plugin starts once.
        let _ = self.0.places.set(places);
        let (kept, problems) = self.with(None, |around| around.kept(&left.operations));
        self.0.worlds.log(&problems);
        self.0.worlds.change(|view| view.kept = kept);
        self.0.next.store(left.next, Ordering::Relaxed);
        for (number, operation) in left.operations {
            let name = operation.key().short().to_owned();
            let what = Waiting {
                operation,
                asker: Listener::Somebody(Sender::Console.into()),
                resumed: Some(number),
                order: left.orders.get(&number).cloned(),
            };
            if let Err(busy) = self.add(what, Turns::Asked) {
                self.0.worlds.tell(Sender::Console, busy.message(&name));
            }
        }
        self.sweep();
        self.look_at_kept();
        let waits = self.0.worlds.view().settings.world.wait_for_worlds;
        self.look_around(waits.then_some(ctx));
        Ok(())
    }

    /// Takes in the worlds that are there and loads those that shall be. With the context of the
    /// start they are open when this returns.
    fn look_around(&self, ctx: Option<&Ctx<'_>>) {
        for world in World::all().unwrap_or_default() {
            self.take_in(world, true);
        }
        self.leave_unloaded();
        let due = loads(&self.0.worlds.view());
        for load in due {
            let what = Waiting {
                operation: Box::new(load),
                asker: Listener::Start,
                resumed: None,
                order: None,
            };
            // Whoever has the world already does something else with it.
            if self.add(what, Turns::AtLast) == Err(Busy::Full) {
                break;
            }
        }
        self.go_on(ctx);
    }

    fn add(&self, what: Waiting, turns: Turns) -> std::result::Result<(), Busy> {
        let keys = what.operation.keys();
        let weight = what.operation.weight();
        lock(&self.0.queue).add(keys, weight, turns, what)
    }

    /// Begins what may begin: beside the tick, or here and now with the context of the start.
    fn go_on(&self, ctx: Option<&Ctx<'_>>) {
        let view = self.0.worlds.view();
        // As long as the file of the worlds cannot be read, everything waits.
        if view.is_closed || self.0.places.get().is_none() {
            return;
        }
        let at_once = usize::try_from(view.settings.world.create_limit_at_once).unwrap_or(1);
        drop(view);
        loop {
            let next = lock(&self.0.queue).begin(at_once);
            let Some(what) = next else {
                return;
            };
            if let Some(ctx) = ctx {
                self.begin(what, Some(ctx));
            } else {
                let key = what.operation.key().clone();
                let works = self.clone();
                self.beside(&key, 0, move || {
                    works.begin(what, None);
                    works.go_on(None);
                });
            }
        }
    }

    /// Does something beside the tick, so many ticks later.
    fn beside(&self, key: &Key, ticks: u64, what: impl FnOnce() + Send + 'static) {
        self.later(Owner::Background, key, ticks, |_| what());
    }

    fn later(
        &self,
        owner: Owner,
        key: &Key,
        ticks: u64,
        what: impl FnOnce(&Ctx<'_>) + Send + 'static,
    ) {
        let asked = scheduler::run_on(owner, ticks, move |ctx| {
            what(ctx);
            Ok(())
        });
        if let Err(why) = asked {
            // The server is stopping. The next start goes on with what an intent stands for.
            trouble::note("work on worlds", &why);
            error!("work on {} stops: {why}", key.as_str());
            lock(&self.0.queue).over(key);
        }
    }

    fn begin(&self, what: Waiting, ctx: Option<&Ctx<'_>>) {
        let key = what.operation.key().clone();
        // That was about something else.
        let keys = what.operation.keys();
        lock(&self.0.refused).retain(|key, _| !keys.contains(key));
        let is_new = what.resumed.is_none() && what.asker.is_somebody();
        if let Some(order) = &what.order {
            self.0.orders.runs(order);
        }
        let run = if let Some(number) = what.resumed {
            Ok(Run::resume(what.operation, number))
        } else {
            let number = self.0.next.fetch_add(1, Ordering::Relaxed);
            self.with(ctx, |around| Run::begin(what.operation, number, around))
        };
        let (asker, order) = (what.asker, what.order);
        match run.map(|run| run.ordered(order.clone())) {
            Ok(run) if is_new && self.0.worlds.others().are_asked() => {
                self.ask_others(Job { run, asker });
            }
            Ok(run) => self.carry_on(Job { run, asker }, ctx),
            Err(why) => {
                lock(&self.0.queue).over(&key);
                let refused = why.clone();
                let why = match asker {
                    Listener::Somebody(_) | Listener::Order(_) | Listener::Rest => why,
                    Listener::Start | Listener::Visitor => {
                        let worlds = &self.0.worlds;
                        worlds.change(|view| cannot_load(view, &key, why))
                    }
                };
                self.tell(&asker, why, true);
                self.end(order, Ending::Failed(refused.clone()));
                self.has_ended(&keys, Some(&refused));
            }
        }
    }

    /// Asks other plugins whether it may be done, before anything is. Nobody waits long for them.
    fn ask_others(&self, job: Job) {
        let view = self.0.worlds.view();
        let (deed, player) = (job.run.operation().deed(&view), job.asker.player());
        let about = Message::text(&*deed.world.name);
        let (me, late) = (self.clone(), self.0.worlds.clone());
        self.0.worlds.others().refuse_beside(
            move |number| deed.question(number, player),
            move || {
                let line = Message::new("work.silent").arg(PATIENCE.as_secs());
                late.tell(Sender::Console, line.arg(about).tone(Tone::Error));
            },
            move |refused| {
                if let Some(why) = refused {
                    lock(&me.0.queue).over(job.run.operation().key());
                    me.end(job.run.order().cloned(), Ending::Failed(why.clone()));
                    me.tell(&job.asker, why.tone(Tone::Error), true);
                } else {
                    me.carry_on(job, None);
                }
                me.go_on(None);
            },
        );
    }

    /// Tells other plugins what has been done and then goes on: so they hear it again if the server
    /// crashes before the end, or before those who follow it are done.
    fn tell_others(&self, job: Job, deed: &Deed) {
        let others = self.0.worlds.others().clone();
        let news = deed.news(job.asker.player(), &self.0.worlds.view());
        let about = Message::text(&*deed.world.name);
        let (key, works) = (job.run.operation().key().clone(), self.clone());
        self.later(Owner::Global, &key.clone(), 0, move |ctx| {
            let worlds = works.0.worlds.clone();
            let late = move |who: String| {
                let line = Message::new("work.not-followed").arg(FOLLOWING.as_secs());
                let line = line.arg(about).arg(Message::text(who));
                worlds.tell(Sender::Console, line.tone(Tone::Error));
            };
            others.tell_and_wait(ctx, news, late, move || {
                works.clone().beside(&key, 0, move || {
                    works.carry_on(job, None);
                    works.go_on(None);
                });
            });
        });
    }

    /// Tells other plugins that a world was opened or closed by somebody else.
    fn tell_of(&self, what: What, key: &Key) {
        let event = self.0.worlds.others().world;
        let view = self.0.worlds.view();
        if event.is_heard() && view.get(key).is_some() && !lock(&self.0.queue).has(key) {
            let deed = Deed::new(what, Named::of(&view, key));
            event.tell_soon(vec![deed.news(None, &view)]);
        }
    }

    /// Does steps until one has to wait, or all are done.
    fn carry_on(&self, mut job: Job, ctx: Option<&Ctx<'_>>) {
        let key = job.run.operation().key().clone();
        loop {
            let refused = lock(&self.0.refused).remove(job.run.focus());
            let now = self.0.began.elapsed();
            let turn = self.with(ctx, |around| job.run.turn(around, refused, now));
            if job.run.has_new_going() {
                self.sweep();
            }
            match turn {
                Turn::Again => {}
                Turn::Tell(deed) => {
                    let is_heard = self.0.worlds.others().world.is_heard();
                    // What SoulWorlds opens by itself is no news.
                    if is_heard && job.asker.is_somebody() {
                        // At the start too: the intent stays until they have heard it.
                        return self.tell_others(job, &deed);
                    }
                }
                // This is the server's thread already.
                Turn::OnTick if ctx.is_some() => {
                    self.with(ctx, |around| job.run.shift(around));
                }
                Turn::OnTick => {
                    let works = self.clone();
                    self.later(Owner::Global, &key.clone(), 0, move |_| {
                        timed("admin.usage.shift", || {
                            works.with(None, |around| job.run.shift(around));
                        });
                        let again = works.clone();
                        again.beside(&key, 0, move || {
                            works.carry_on(job, None);
                            works.go_on(None);
                        });
                    });
                    return;
                }
                Turn::Later { ticks, why } => {
                    if let Some(why) = why {
                        self.tell(&job.asker, why, true);
                    }
                    let works = self.clone();
                    self.beside(&key, ticks, move || {
                        works.carry_on(job, None);
                        works.go_on(None);
                    });
                    return;
                }
                Turn::Over(ending, answer) => {
                    let after = self.with(ctx, |around| job.run.after(around, &ending));
                    lock(&self.0.queue).over(&key);
                    self.end(job.run.order().cloned(), ending.clone());
                    // Before anybody knows that they can go there.
                    if after.has_new_spawn {
                        ground::adjust(&self.0.looks, &self.0.worlds.view(), &key);
                    }
                    self.tell(&job.asker, answer, ending != Ending::Done);
                    let keys = job.run.operation().keys();
                    self.come_after(after, &keys);
                    self.has_ended(
                        &keys,
                        match &ending {
                            Ending::Done => None,
                            Ending::Failed(why) | Ending::Unopened(why) => Some(why),
                        },
                    );
                    if ending == Ending::Done {
                        self.look_at_kept();
                    }
                    return;
                }
            }
        }
    }

    /// Loads what an operation has unloaded, and lets players come back.
    fn come_after(&self, after: After, keys: &[Key]) {
        for key in keys {
            self.0.away.over(key, after.back, self.0.began.elapsed());
        }
        for load in after.loads {
            let what = Waiting {
                operation: Box::new(load),
                asker: Listener::Start,
                resumed: None,
                order: None,
            };
            // Somebody else does something with it by now.
            let _ = self.add(what, Turns::Asked);
        }
        // Those whose world is open already.
        for key in keys {
            if let Ok(Some(world)) = opened::find(key)
                && About::of(world).is_ok_and(|about| about.is_loaded)
            {
                self.0.away.come_back(key, world, self.0.began.elapsed());
            }
        }
    }

    /// Writes down how an order has ended.
    fn note_end(&self, order: &Arc<Order>, ending: &Ending) -> io::Result<()> {
        let why = match ending {
            Ending::Done => None,
            Ending::Failed(why) | Ending::Unopened(why) => {
                let texts = self.0.worlds.texts();
                Some(texts.map_or_else(|| format!("{why:?}"), |texts| texts.plain(why)))
            }
        };
        let Some(places) = self.0.places.get() else {
            return Err(io::Error::other("the plugin has not started"));
        };
        self.0.orders.end(places, order, (How::from(ending), why))
    }

    /// An order is over, if nobody has written that down yet. Tries it until it works.
    pub fn end(&self, order: Option<Arc<Order>>, ending: Ending) {
        let Some(order) = order.filter(|order| self.0.orders.is_open(order)) else {
            return;
        };
        let Err(error) = self.note_end(&order, &ending) else {
            return;
        };
        error!("the end of an order cannot be written down yet: {error}");
        let works = self.clone();
        let again = scheduler::run_on(Owner::Background, NOTING, move |_| {
            works.end(Some(order), ending);
            Ok(())
        });
        if let Err(why) = again {
            trouble::note("the end of an order", &why);
        }
    }

    fn with<R>(&self, ctx: Option<&Ctx<'_>>, what: impl FnOnce(&Around<'_>) -> R) -> R {
        // Nothing begins before they are known.
        let nowhere = Places {
            server: "".into(),
            level: "".into(),
            own: "".into(),
        };
        what(&Around {
            disk: &RealDisk,
            places: self.0.places.get().unwrap_or(&nowhere),
            server: &server::Here { works: self, ctx },
        })
    }

    fn tell(&self, asker: &Listener, what: Message, is_problem: bool) {
        let to = match asker {
            Listener::Somebody(asker)
                if player(asker.sender)
                    .is_some_and(|id| Player::new(Uuid::from_u128(id)).info().is_err()) =>
            {
                // They have left, and somebody has to know.
                Sender::Console.into()
            }
            Listener::Somebody(asker) => asker.clone(),
            Listener::Order(_) | Listener::Start | Listener::Visitor if is_problem => {
                Sender::Console.into()
            }
            Listener::Order(_) | Listener::Start | Listener::Visitor | Listener::Rest => return,
        };
        self.0.worlds.tell(to, what);
    }

    /// The server has just opened a world, whoever has asked for it.
    pub fn loaded(&self, ctx: &Ctx<'_>, world: World) {
        let key = world.dimension().ok().and_then(|id| Key::parse(&id));
        let spawn = key.and_then(|key| lock(&self.0.spawns).remove(&key));
        if let Some(spawn) = spawn {
            let [x, y, z] = spawn.at;
            let to = Location {
                world: world.0,
                pos: Vec3 { x, y, z },
                yaw: spawn.yaw,
                pitch: spawn.pitch,
            };
            if let Err(why) = ctx.world(world.0).set_spawn_point(&to) {
                trouble::note("the pitch of a spawn", &why);
                error!("the spawn of a new world has no pitch: {why}");
            }
        }
        self.opened(world);
        if let Some(key) = world.dimension().ok().and_then(|id| Key::parse(&id)) {
            self.tell_of(What::Load, &key);
            self.0.away.come_back(&key, world, self.0.began.elapsed());
        }
    }

    /// A world is open. Also for one that has been for a while.
    pub fn opened(&self, world: World) {
        self.take_in(world, false);
    }

    /// `was_there`: it may have been open before anybody looked.
    fn take_in(&self, world: World, was_there: bool) {
        let (Ok(about), Ok(dimension)) = (About::of(world), world.dimension()) else {
            return;
        };
        let Some(key) = Key::parse(&dimension).filter(|_| about.is_loaded) else {
            return;
        };
        if about.is_configured {
            let mut configured = lock(&self.0.configured);
            if !configured.contains(&key) {
                configured.push(key.clone());
            }
        }
        let known = self.0.worlds.view();
        if known
            .at(opened::number(world.0))
            .is_some_and(|world| world.entry.key == key)
        {
            return;
        }
        let is_known = was_there && known.get(&key).is_some() && !about.is_configured;
        self.note_opener(&key, is_known);
        let arrival = about.arrival(world, key);
        let wrong = self.0.worlds.change(|view| arrive(view, &arrival));
        if let Some(wrong) = wrong {
            self.0.worlds.tell(Sender::Console, wrong);
        }
    }

    /// The server is taking a world out, whoever has asked for it.
    pub fn leaves(&self, key: &Key, number: WorldNumber) {
        let is_ours = lock(&self.0.queue).has(key);
        let is_known = self.0.worlds.view().at(number).is_some();
        if is_ours || !is_known {
            return;
        }
        self.0.worlds.change(|view| {
            view.set_status(key, Status::Closing(number));
        });
        self.watch(key.clone(), number);
    }

    /// Looks once a tick whether a world has gone that somebody else has unloaded.
    fn watch(&self, key: Key, number: WorldNumber) {
        let works = self.clone();
        let gone = key.clone();
        self.beside(&gone, 1, move || {
            if matches!(opened::find(&key), Ok(None)) {
                let has_gone = works.0.worlds.change(|view| {
                    let status = view.get(&key).map(|world| &world.status);
                    let has_gone = status == Some(&Status::Closing(number));
                    if has_gone {
                        view.set_status(&key, Status::Unloaded(Why::ByHand));
                    }
                    has_gone
                });
                if has_gone {
                    works.tell_of(What::Unload, &key);
                }
                return;
            }
            // It may have come back, or an operation has taken it.
            let view = works.0.worlds.view();
            let status = view.get(&key).map(|world| &world.status);
            if status == Some(&Status::Closing(number)) {
                works.watch(key, number);
            }
        });
    }

    /// A world has not come, for this reason.
    pub fn stays_away(&self, key: &Key, why: Message) {
        lock(&self.0.spawns).remove(key);
        // Under the lock, so that an operation cannot end between the two.
        if lock(&self.0.queue).has(key) {
            lock(&self.0.refused).insert(key.clone(), why);
        }
    }

    /// A world has not gone, for this reason.
    pub fn stays(&self, key: &Key, why: Message) {
        if lock(&self.0.queue).has(key) {
            lock(&self.0.refused).insert(key.clone(), why);
            return;
        }
        let view = self.0.worlds.view();
        if let Some(Status::Closing(number)) = view.get(key).map(|world| &world.status) {
            let number = *number;
            self.0.worlds.change(|view| {
                view.set_status(key, Status::Open(number));
            });
        }
    }

    /// A backup begins to read the worlds, or has ended.
    pub fn back_up(&self, is_running: bool) {
        self.0.is_backing_up.store(is_running, Ordering::Relaxed);
    }
}

impl Files for Works {
    fn reload(&self) -> Renewed {
        let renewed = self.0.worlds.reload();
        // New worlds may be among them, and what waited for a file to be repaired goes on.
        self.look_around(None);
        // They may be kept for a shorter time now, and what could not be deleted is tried again.
        self.0.cleaning.forget_tries();
        self.sweep();
        self.look_at_kept();
        renewed
    }

    fn stored(&self) -> Arc<Settings> {
        self.0.worlds.stored()
    }

    fn configure(&self, key: &str, typed: &str) -> std::result::Result<Configured, Vec<Problem>> {
        let set = self.0.worlds.configure(key, typed);
        // Kept worlds may have to go sooner now.
        self.look_at_kept();
        set
    }

    fn settle(
        &self,
        edit: &mut dyn FnMut(&Settings) -> Settings,
    ) -> std::result::Result<Vec<String>, Vec<Problem>> {
        let set = self.0.worlds.settle(edit);
        self.look_at_kept();
        set
    }
}
