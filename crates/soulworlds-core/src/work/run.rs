//! Carries out an operation, one step after the other.

use std::fmt;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use soulkit::folders::{self, Disk, Work};
use soulkit::message::Message;

use super::order::Order;
use super::place::{Place, Places, failed};
use super::spot::Spot;
use super::start::loads;
use super::{
    Back, Check, Did, Ending, Found, Load, Opening, Operation, Past, Step, Until, check, intent,
    next,
};
use crate::name::Key;
use crate::outside::Deed;
use crate::view::{Status, View, Why, WorldNumber};
use crate::world::Identity;

/// How long players have to leave a world that is to go: loading screens end sooner.
const PATIENCE: Duration = Duration::from_secs(10);
/// Ticks until something is tried again that has failed: a full disk, a file somebody repairs.
const AGAIN: u64 = 100;
/// Ticks between two looks whether a backup is over.
const BACKUP: u64 = 20;
/// How long a folder is copied at a stretch.
const SLICE: Duration = Duration::from_millis(200);
/// From when on and how often one is told how far a copy is.
const REPORT: Duration = Duration::from_secs(5);
/// How often a folder is tried again that Windows does not let go, and after how many ticks.
const TRIES: u32 = 10;
const NEXT_TRY: u64 = 10;
/// How often the server is asked again to unload a world it has refused, each time after [`NEXT_TRY`]:
/// a task of a plugin that waits for the world is over soon.
const UNLOADS: u32 = 6;
/// The bytes of a megabyte.
const MEGABYTE: u64 = 1_000_000;
/// The server does not copy more slowly than that, in bytes a second.
const SLOWEST: u64 = 1 << 20;

/// Whether the server has a world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loaded {
    /// It does not know it, and nothing writes into its folder.
    #[default]
    Gone,
    /// It is about to open it.
    Opening,
    /// It is loaded, and the view knows it.
    Open(WorldNumber),
}

/// What the steps need of the server. Everything here is called beside the tick and may touch
/// files.
pub trait Server {
    /// Whether it has this world.
    fn find(&self, key: &Key) -> Loaded;
    /// Asks it to open a world. How that ends shows later.
    fn open(&self, key: &Key, how: &Opening) -> Result<(), String>;
    /// Asks it to unload one. How that ends shows later.
    fn unload(&self, key: &Key, is_saved: bool) -> Result<(), String>;
    /// Asks it to copy a loaded world to a new one while it runs on, at most so many bytes a second (0:
    /// no limit); `false` if it never can. How that ends, [`copied`](Self::copied) tells.
    fn snapshot(&self, key: &Key, to: &Key, speed: u64) -> Result<bool, String>;
    /// How far the copy to this world is, once that is known.
    fn far(&self, to: &Key) -> Option<Far>;
    /// How the copy to this world has ended, once; `None` while it goes on.
    fn copied(&self, to: &Key) -> Option<Result<(), String>>;
    /// Whether it copies a loaded world, and unloads none without a save meanwhile.
    fn is_copying(&self) -> bool;
    /// Deletes one that is not loaded.
    fn delete(&self, key: &Key) -> Result<(), String>;
    /// The names of the players in one.
    fn people(&self, key: &Key) -> Vec<Box<str>>;
    /// Whether somebody is on the way to one.
    fn is_needed(&self, key: &Key) -> bool;
    /// Sends them away. They leave one by one.
    fn send_away(&self, key: &Key);
    /// Whether the server's own settings name this world, so that it is loaded at every start.
    fn is_configured(&self, key: &Key) -> bool;
    /// Whether a backup reads the worlds.
    fn is_backing_up(&self) -> bool;
    /// The seconds since 1970.
    fn now(&self) -> u64;
    /// The bytes that still fit where this folder is, if the system tells.
    fn room(&self, folder: &Path) -> Option<u64>;
    /// An identity nobody has.
    fn draw(&self) -> Identity;
    /// A clock for how long something takes.
    fn clock(&self) -> Duration;
    /// The worlds.
    fn view(&self) -> Arc<View>;
    /// Changes them.
    fn change(&self, edit: &mut dyn FnMut(&mut View));
    /// Writes them. When it answers, they are on the disk.
    fn save(&self) -> io::Result<()>;
    /// Writes down how an order has ended. When it answers, that is on the disk.
    fn note_end(&self, order: &Arc<Order>, ending: &Ending) -> io::Result<()>;
}

/// What work on worlds has around it.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    /// The disk.
    pub disk: &'a dyn Disk,
    /// Where everything lies.
    pub places: &'a Places,
    /// The server.
    pub server: &'a dyn Server,
}

impl fmt::Debug for Around<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Around")
            .field("places", self.places)
            .finish_non_exhaustive()
    }
}

/// An operation on its way.
#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each says something of its own"
)]
pub struct Run {
    operation: Box<dyn Operation>,
    /// That of its intent.
    number: u64,
    past: Past,
    is_resumed: bool,
    failed: Option<Message>,
    loaded: Loaded,
    place: Place,
    spots: Vec<Place>,
    /// Whether the places have been flushed that an earlier run of the server has changed.
    is_flushed: bool,
    /// Whether the last step was to wait.
    is_waiting: bool,
    /// When the players were sent away.
    sent: Option<Duration>,
    said: Option<Message>,
    copying: Option<Copying>,
    /// The copy the server makes.
    snapshot: Option<Snapshot>,
    has_no_snapshot: bool,
    /// A folder that is to be renamed on the server's thread, or has been.
    shift: Option<Shift>,
    /// The world the server has been asked to unload last, until the next step.
    leaving: Option<Leaving>,
    /// The worlds it has unloaded.
    unloaded: Vec<Key>,
    /// Whether a folder waits to be deleted.
    has_going: bool,
    /// What it has done, once the tables say so.
    deed: Option<Deed>,
    /// Whose order it is, and how that ends, once the tables say so.
    order: Option<Arc<Order>>,
    ending: Option<Ending>,
}

/// A world that is being unloaded.
#[derive(Debug)]
struct Leaving {
    is_saved: bool,
    /// How often the server has refused.
    refusals: u32,
    /// Whether it is to be asked again.
    is_due: bool,
}

/// A copy on its way.
#[derive(Debug)]
struct Copying {
    work: Work,
    /// The bytes of the whole.
    all: u64,
    /// When it began, and when somebody was told last.
    since: Duration,
    said: Duration,
    /// The bytes it has written.
    written: u64,
}

impl Copying {
    fn far(&self) -> Far {
        Far {
            done: self.work.done().bytes,
            all: self.all,
        }
    }
}

/// A copy the server makes.
#[derive(Debug)]
struct Snapshot {
    /// The new world.
    to: Key,
    far: Option<Far>,
    /// When it began, or somebody was told last.
    said: Duration,
}

/// How far a copy is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Far {
    /// The bytes that are copied.
    pub done: u64,
    /// The bytes of the whole.
    pub all: u64,
}

impl Far {
    /// What one is told about it.
    pub fn message(self) -> Message {
        let megabytes = |bytes: u64| Message::text((bytes / MEGABYTE).to_string());
        let copied = Message::new("work.copying").arg(megabytes(self.done));
        copied.arg(megabytes(self.all))
    }

    /// The same if nobody has been told for a while.
    fn news(self, said: &mut Duration, now: Duration) -> Option<Message> {
        let is_due = now >= *said + REPORT;
        is_due.then(|| {
            *said = now;
            self.message()
        })
    }
}

/// A folder that is renamed.
#[derive(Debug)]
struct Shift {
    from: PathBuf,
    to: PathBuf,
    is_going: bool,
    /// The worlds that must not be loaded meanwhile.
    homes: Vec<Key>,
    tries: u32,
    state: Shifted,
}

/// How far that is.
#[derive(Clone, Debug)]
enum Shifted {
    NotYet,
    /// It is tried again after so many ticks.
    Waits(u64, Option<Message>),
    Done,
    Failed(Message),
}

/// What is left to do when an operation is over.
#[derive(Clone, Debug, Default)]
pub struct After {
    /// Worlds to be loaded: it has unloaded them, or an earlier run of the server left them so.
    pub loads: Vec<Load>,
    /// Where the players who were sent away come back to.
    pub back: Back,
    /// Whether its spawn may be where nobody can stand.
    pub has_new_spawn: bool,
}

/// What comes after a turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    /// The next one, at once.
    Again,
    /// The next one after so many ticks.
    Later {
        /// At least 1.
        ticks: u64,
        /// Why it takes longer, if that is worth saying.
        why: Option<Message>,
    },
    /// [`Run::shift`] on the server's thread, then the next one.
    OnTick,
    /// Other plugins are told of this, then the next one.
    Tell(Box<Deed>),
    /// Nothing. This is the answer, and how it has ended.
    Over(Ending, Message),
}

/// How many bytes a second are copied at most; 0: no limit.
fn speed(around: &Around<'_>) -> u64 {
    u64::from(around.server.view().settings.files.copy_speed) * MEGABYTE
}

impl Run {
    /// Looks whether an operation can be done, on the disk as well. Its intent gets this number.
    pub fn begin(
        mut operation: Box<dyn Operation>,
        number: u64,
        around: &Around<'_>,
    ) -> Result<Self, Message> {
        let view = around.server.view();
        // Since somebody has asked, the worlds may have changed.
        check(&*operation, &view)?;
        operation.prepare(around, &view)?;
        Ok(Self::new(operation, number))
    }

    /// Goes on with what an earlier run of the server has left.
    pub fn resume(operation: Box<dyn Operation>, number: u64) -> Self {
        let mut run = Self::new(operation, number);
        run.past.add(Did::Note);
        run.is_resumed = true;
        run
    }

    fn new(operation: Box<dyn Operation>, number: u64) -> Self {
        Self {
            operation,
            number,
            past: Past::default(),
            is_resumed: false,
            failed: None,
            loaded: Loaded::Gone,
            place: Place::Empty,
            spots: Vec::new(),
            is_flushed: false,
            is_waiting: false,
            sent: None,
            said: None,
            copying: None,
            snapshot: None,
            has_no_snapshot: false,
            shift: None,
            leaving: None,
            unloaded: Vec::new(),
            has_going: false,
            deed: None,
            order: None,
            ending: None,
        }
    }

    /// It is what somebody has ordered.
    #[must_use]
    pub fn ordered(self, order: Option<Arc<Order>>) -> Self {
        Self { order, ..self }
    }

    /// Whose order it is.
    pub const fn order(&self) -> Option<&Arc<Order>> {
        self.order.as_ref()
    }

    /// Whether since the last time a folder has come to those nobody needs any more, which
    /// [`Around::going`] deletes. It must not wait for the end: a full disk needs the room.
    pub fn has_new_going(&mut self) -> bool {
        mem::take(&mut self.has_going)
    }

    /// How far a copy is, while one is made.
    pub fn far(&self) -> Option<Far> {
        let own = self.copying.as_ref().map(Copying::far);
        own.or_else(|| self.snapshot.as_ref()?.far)
    }

    /// The world the next step is about.
    pub fn focus(&self) -> &Key {
        self.operation.focus(self.past, self.is_resumed)
    }

    /// What it does.
    pub fn operation(&self) -> &dyn Operation {
        &*self.operation
    }

    /// Does the next step. `failed` is why the server could not do what it was asked for, once it
    /// has said so; `now` is any clock that goes on. Touches files.
    pub fn turn(&mut self, around: &Around<'_>, failed: Option<Message>, now: Duration) -> Turn {
        if self.is_resumed && !self.is_flushed {
            // What the earlier run has renamed was perhaps never flushed.
            if let Err(error) = self.flush(around) {
                let why = super::place::failed(&around.places.own)(error);
                return self.again(AGAIN, Some(why));
            }
            self.is_flushed = true;
        }
        if let Some(turn) = self.after_shift(around) {
            return turn;
        }
        if self.copying.is_some() {
            return self.go_on_copying(around);
        }
        if let Some(mut copy) = self.snapshot.take() {
            match around.server.copied(&copy.to) {
                None => {
                    copy.far = around.server.far(&copy.to).or(copy.far);
                    let now = around.server.clock();
                    let why = copy.far.and_then(|far| far.news(&mut copy.said, now));
                    self.snapshot = Some(copy);
                    return Turn::Later { ticks: 1, why };
                }
                Some(Ok(())) => self.past.add(Did::Snapshot),
                Some(Err(why)) => return self.no_snapshot(around, why),
            }
        }
        let failed = match self.unload_again(around, failed) {
            Ok(turn) => return turn,
            Err(failed) => failed,
        };
        let has_news = failed.is_some();
        self.failed = failed.or(self.failed.take());
        let found = match self.look(around, has_news, now) {
            Ok(found) => found,
            Err(why) => return self.again(AGAIN, Some(why)),
        };
        let step = next(&*self.operation, &found);
        self.is_waiting = matches!(step, Step::Wait(_));
        if step.waits_for_backup() && around.server.is_backing_up() {
            return self.again(BACKUP, Some(Message::new("work.backup")));
        }
        if step.waits_for_snapshot() && around.server.is_copying() {
            return self.again(BACKUP, Some(Message::new("work.snapshot")));
        }
        match step {
            Step::Snapshot(to) => self.begin_snapshot(around, to),
            Step::Copy { to, without } => self.begin_copy(around, &to, &without),
            Step::Shift { from, to } => self.begin_shift(around, &from, &to),
            Step::Wait(until) => {
                let names = found.people.iter().map(|name| Message::text(&**name));
                let why = (until == Until::Empty)
                    .then(|| Message::new("work.leaving").arg(Message::listed(names)));
                self.again(1, why)
            }
            Step::End(ending) => self.over(ending, around),
            Step::Tell => {
                self.past.add(Did::Tell);
                let deed = self.deed.take();
                deed.map_or(Turn::Again, |deed| Turn::Tell(Box::new(deed)))
            }
            step => self.do_step(&step, around, &found, now),
        }
    }

    /// Asks once more for what the server has refused only for the moment. `Err`: there is nothing to
    /// ask for, and this is why something has failed.
    fn unload_again(
        &mut self,
        around: &Around<'_>,
        failed: Option<Message>,
    ) -> Result<Turn, Option<Message>> {
        let key = self.focus().clone();
        let Some(leaving) = &mut self.leaving else {
            return Err(failed);
        };
        if failed.is_some() && leaving.refusals < UNLOADS {
            leaving.refusals += 1;
            leaving.is_due = true;
            return Ok(self.again(NEXT_TRY, None));
        }
        if !mem::take(&mut leaving.is_due) || around.server.find(&key) == Loaded::Gone {
            return Err(failed);
        }
        let asked = around.server.unload(&key, leaving.is_saved);
        asked.map_err(|why| Some(Message::text(why)))?;
        Ok(self.again(1, None))
    }

    fn look(
        &mut self,
        around: &Around<'_>,
        has_news: bool,
        now: Duration,
    ) -> Result<Found, Message> {
        let key = &self.focus().clone();
        let loaded = around.server.find(key);
        // While it waits, only that can change what lies there.
        if !self.is_waiting || has_news || loaded != self.loaded {
            self.place = around.look(key)?;
            let spots = self.operation.spots();
            let looks = spots
                .iter()
                .map(|spot| around.look_at(&around.places.spot(spot)));
            self.spots = looks.collect::<Result<_, _>>()?;
        }
        self.loaded = loaded;
        let people = match loaded {
            Loaded::Open(_) => around.server.people(key),
            Loaded::Gone | Loaded::Opening => Vec::new(),
        };
        let is_gone = loaded == Loaded::Gone && self.unloaded.contains(key);
        let mut view = around.server.view();
        let status = |view: &View| view.get(key).map(|world| world.status.clone());
        let why = match status(&view) {
            Some(Status::Closing(_)) => Some(Why::ByHand),
            Some(Status::Leaving(_)) => Some(Why::Empty),
            _ => None,
        };
        if let Some(why) = why.filter(|_| is_gone) {
            // It may stay away for a while.
            around.server.change(&mut |view| {
                view.set_status(key, Status::Unloaded(why.clone()));
            });
            view = around.server.view();
        }
        Ok(Found {
            entry: view.get(key).map(|world| Arc::clone(&world.entry)),
            loaded,
            place: self.place.clone(),
            spots: self.spots.clone(),
            people,
            is_needed: self.operation.is_for_rest() && around.server.is_needed(key),
            is_late: self.sent.is_some_and(|sent| now >= sent + PATIENCE),
            past: self.past,
            is_resumed: self.is_resumed,
            has_no_snapshot: self.has_no_snapshot,
            failed: self.failed.clone(),
        })
    }

    fn do_step(&mut self, step: &Step, around: &Around<'_>, found: &Found, now: Duration) -> Turn {
        let work = around.places.work();
        self.leaving = None;
        let done = match step {
            Step::Settle(_) | Step::Strike => {
                // It has to come to its end, so this is tried until it works.
                if let Err(error) = self.finish(step, around) {
                    return self.again(AGAIN, Some(failed(&around.places.own)(error)));
                }
                Ok(())
            }
            Step::Note => {
                let noted = intent::write(
                    around.disk,
                    around.places,
                    self.number,
                    self.operation(),
                    self.order.as_deref(),
                );
                noted.map_err(|error| {
                    // Nothing has happened, so nothing may come of it at the next start.
                    let _ = intent::strike(around.disk, around.places, self.number);
                    failed(&work)(error)
                })
            }
            Step::Renumber => match &found.place {
                Place::World { path, .. } => around.renumber(path).map_err(failed(path)),
                _ => Ok(()),
            },
            Step::Keep => {
                let keep = |kept| around.keep(kept);
                let kept = self.operation.keeps().map_or(Ok(()), keep);
                kept.map_err(failed(&around.places.deleted()))
            }
            Step::Forget(number) => {
                let forgotten = around.forget(*number);
                forgotten.map_err(failed(&around.places.deleted()))
            }
            Step::Equip {
                identity,
                from,
                files,
                to,
            } => {
                let to = around.places.spot(to);
                let from = from.as_ref().map(|from| around.places.spot(from));
                let equipped = around.equip(&to, *identity, self.focus(), from.as_deref(), files);
                equipped.map_err(failed(&to))
            }
            Step::Adopt { identity, without } => {
                let folder = found.place.path();
                let adopted = around.adopt(folder, *identity, without);
                adopted.map_err(failed(folder))
            }
            _ => self.ask(step, around, found.loaded, now),
        };
        if let Err(why) = done {
            self.fail(why);
        }
        // A step that has failed counts as well: the operation is taken back after it, except that
        // without an intent there is nothing to take back.
        if let Some(did) = step.did()
            && !(did == Did::Note && self.failed.is_some())
        {
            self.past.add(did);
        }
        Turn::Again
    }

    fn fail(&mut self, why: Message) {
        self.failed = Some(match self.failed.take() {
            // Taking it back has failed as well.
            Some(first) => Message::join([first, Message::text(" "), why]),
            None => why,
        });
    }

    /// Has the server copy the world. One it cannot copy like that is unloaded and copied by us.
    fn begin_snapshot(&mut self, around: &Around<'_>, to: Key) -> Turn {
        let key = self.focus().clone();
        let speed = match speed(around) {
            0 => 0,
            speed => speed.max(SLOWEST),
        };
        match around.server.snapshot(&key, &to, speed) {
            Ok(true) => {
                self.snapshot = Some(Snapshot {
                    to,
                    far: None,
                    said: around.server.clock(),
                });
                self.again(1, None)
            }
            Ok(false) => {
                self.has_no_snapshot = true;
                if key.is_main() {
                    return Turn::Again;
                }
                match around.movable(&key, key.short()) {
                    Ok(_) => self.again(1, Some(Message::new("work.clone.unloads"))),
                    Err(why) => {
                        self.fail(why);
                        Turn::Again
                    }
                }
            }
            Err(why) => self.no_snapshot(around, why),
        }
    }

    /// The server has made no copy, and nothing of one is left.
    fn no_snapshot(&mut self, around: &Around<'_>, why: String) -> Turn {
        if around.server.is_backing_up() {
            // It has begun in between.
            return self.again(BACKUP, Some(Message::new("work.backup")));
        }
        self.fail(Message::text(why));
        Turn::Again
    }

    fn begin_copy(&mut self, around: &Around<'_>, to: &Spot, without: &[&str]) -> Turn {
        let (from, key) = (self.place.path().to_owned(), self.focus().clone());
        let to = around.places.spot(to);
        let begun = folders::make(around.disk, &around.places.work()).and_then(|()| {
            // A part of a copy nobody has finished.
            match around.disk.look(&to)? {
                Some(_) => around.disk.rename(&to, &around.free_going()?),
                None => Ok(()),
            }
        });
        self.past.add(Did::Copy);
        self.has_going = true;
        if let Err(error) = begun {
            self.fail(failed(&around.places.own)(error));
            return Turn::Again;
        }
        let all = around.measure(&from).unwrap_or(0);
        let now = around.server.clock();
        self.copying = Some(Copying {
            work: Work::copy(&from, &to).leave_out(Around::left_out(&key, &from, without)),
            all,
            since: now,
            said: now,
            written: 0,
        });
        Turn::Again
    }

    /// Copies for a moment, and rests if that was faster than allowed.
    fn go_on_copying(&mut self, around: &Around<'_>) -> Turn {
        let Some(copying) = &mut self.copying else {
            return Turn::Again;
        };
        let speed = speed(around);
        let began = around.server.clock();
        loop {
            match copying.work.go_on(around.disk) {
                Ok(Some(written)) => copying.written += written,
                Ok(None) => {
                    self.copying = None;
                    return Turn::Again;
                }
                Err(why) => {
                    self.copying = None;
                    self.fail(Message::text(why.to_string()));
                    return Turn::Again;
                }
            }
            let now = around.server.clock();
            let rest = folders::rest(copying.written, speed, now.saturating_sub(copying.since));
            if rest.is_zero() && now < began + SLICE {
                continue;
            }
            let why = copying.far().news(&mut copying.said, now);
            let ticks = u64::try_from(rest.as_millis() / 50).unwrap_or(1).max(1);
            return Turn::Later { ticks, why };
        }
    }

    /// Looks where a folder goes. The rename itself has to come together with the look whether a world
    /// or a backup has it, so it is done on the server's thread.
    fn begin_shift(&mut self, around: &Around<'_>, from: &Spot, to: &Spot) -> Turn {
        let homes = [from, to].into_iter().filter_map(|spot| match spot {
            Spot::Home { key, .. } | Spot::There(key) => Some(key.clone()),
            _ => None,
        });
        let homes = homes.collect();
        let is_going = *to == Spot::Going;
        let to = match to {
            Spot::Going => around.free_going(),
            to => Ok(around.places.spot(to)),
        };
        let ready = to.and_then(|to| {
            folders::make(around.disk, to.parent().unwrap_or(&to))?;
            // An empty folder counts as nothing, but keeps another from coming there.
            if around.look_at(&to) == Ok(Place::Empty) && around.disk.look(&to)?.is_some() {
                around.disk.remove_folder(&to)?;
            }
            Ok(to)
        });
        match ready {
            Ok(to) => {
                self.shift = Some(Shift {
                    from: match from {
                        Spot::There(_) => self.place.path().to_owned(),
                        from => around.places.spot(from),
                    },
                    to,
                    is_going,
                    homes,
                    tries: 0,
                    state: Shifted::NotYet,
                });
                Turn::OnTick
            }
            Err(error) => self.no_shift(failed(&around.places.own)(error)),
        }
    }

    /// The part on the server's thread: one look and one rename.
    pub fn shift(&mut self, around: &Around<'_>) {
        let Some(shift) = &mut self.shift else {
            return;
        };
        let is_loaded = |key: &Key| around.server.find(key) != Loaded::Gone;
        shift.state = if around.server.is_backing_up() {
            Shifted::Waits(BACKUP, Some(Message::new("work.backup")))
        } else if shift.homes.iter().any(is_loaded) {
            Shifted::Failed(Message::new("work.shift.loaded"))
        } else {
            shift.tries += 1;
            match folders::rename(around.disk, &shift.from, &shift.to) {
                Ok(()) => Shifted::Done,
                Err(error) if folders::is_in_use(&error) && shift.tries < TRIES => {
                    Shifted::Waits(NEXT_TRY, None)
                }
                Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
                    Shifted::Failed(Message::new("work.shift.disks"))
                }
                Err(error) => Shifted::Failed(failed(&shift.from)(error)),
            }
        };
    }

    /// Goes on behind a rename; `None`: with the next step.
    fn after_shift(&mut self, around: &Around<'_>) -> Option<Turn> {
        let mut shift = self.shift.take()?;
        match shift.state.clone() {
            Shifted::NotYet => {
                self.shift = Some(shift);
                Some(Turn::OnTick)
            }
            Shifted::Waits(ticks, why) => {
                shift.state = Shifted::NotYet;
                self.shift = Some(shift);
                Some(self.again(ticks, why))
            }
            Shifted::Failed(why) => Some(self.no_shift(why)),
            Shifted::Done => {
                let flushed = folders::flush_rename(around.disk, &shift.from, &shift.to);
                if let Err(error) = flushed {
                    // It is there, and has to last before anything builds on it.
                    let why = failed(&shift.to)(error);
                    self.shift = Some(shift);
                    return Some(self.again(AGAIN, Some(why)));
                }
                self.past.add(Did::Shift);
                self.has_going |= shift.is_going;
                self.is_waiting = false;
                None
            }
        }
    }

    /// A folder could not be renamed. If that was to take something back, it is tried until it works.
    fn no_shift(&mut self, why: Message) -> Turn {
        if self.failed.is_some() {
            return self.again(AGAIN, Some(why));
        }
        self.failed = Some(why);
        Turn::Again
    }

    /// Flushes the names of the folders an operation moves.
    fn flush(&self, around: &Around<'_>) -> io::Result<()> {
        let homes = self.operation.keys().into_iter().flat_map(|key| {
            [false, true].map(|is_own| Spot::Home {
                key: key.clone(),
                is_own,
            })
        });
        for spot in homes.chain(self.operation.spots()) {
            let path = around.places.spot(&spot);
            let folder = path
                .parent()
                .filter(|folder| !folder.as_os_str().is_empty());
            if let Some(folder) = folder
                && around.disk.look(folder)?.is_some()
            {
                around.disk.flush(folder)?;
            }
        }
        Ok(())
    }

    /// The steps that change only what is in memory, here or in the server.
    fn ask(
        &mut self,
        step: &Step,
        around: &Around<'_>,
        loaded: Loaded,
        now: Duration,
    ) -> Result<(), Message> {
        let (server, key) = (around.server, &self.focus().clone());
        let said = |what: Result<(), String>| what.map_err(Message::text);
        match step {
            Step::Begin => server.change(&mut |view| self.operation.begin(view)),
            Step::Close { .. } => {
                if let Loaded::Open(number) = loaded {
                    let status = if self.operation.is_for_rest() {
                        Status::Leaving(number)
                    } else {
                        Status::Closing(number)
                    };
                    server.change(&mut |view| {
                        view.set_status(key, status.clone());
                    });
                }
            }
            Step::SendAway => {
                server.send_away(key);
                self.sent = Some(now);
            }
            Step::Open(how) => {
                server.change(&mut |view| {
                    self.operation.before_open(view);
                    view.set_status(key, Status::Opening);
                });
                return said(server.open(key, how));
            }
            Step::Unload { is_saved } => {
                self.unloaded.push(key.clone());
                self.leaving = Some(Leaving {
                    is_saved: *is_saved,
                    refusals: 0,
                    is_due: false,
                });
                return said(server.unload(key, *is_saved));
            }
            Step::Delete => {
                return server.delete(key).map_err(|why| {
                    let path = self.place.path().display().to_string();
                    let left = Message::new("work.left-behind").arg(Message::text(path));
                    left.arg(Message::text(why))
                });
            }
            // The others touch files.
            _ => {}
        }
        Ok(())
    }

    /// The tables come before the intent goes, so that a crash between them loses nothing.
    fn finish(&mut self, step: &Step, around: &Around<'_>) -> io::Result<()> {
        if let Step::Settle(ending) = step {
            if !matches!(ending, Ending::Failed(_)) {
                self.operation.files(around, &around.server.view())?;
            }
            if self.deed.is_none() {
                self.deed = Some(self.operation.deed(&around.server.view()));
            }
            let end = &mut |view: &mut View| self.operation.end(ending, view);
            around.server.change(end);
            // What others see alone needs no file.
            if self.operation.kind().read.is_some() {
                around.server.save()?;
            }
            self.ending = Some(ending.clone());
            return Ok(());
        }
        // Without the intent nobody would know of the order any more.
        if let (Some(order), Some(ending)) = (&self.order, &self.ending) {
            around.server.note_end(order, ending)?;
        }
        // One that was cut off right after its folder was made counts as nothing, and nobody would look
        // there again.
        for spot in self.operation.spots() {
            if matches!(spot, Spot::Copy(_)) {
                // It stays if something is in it.
                let _ = around.disk.remove_folder(&around.places.spot(&spot));
            }
        }
        intent::strike(around.disk, around.places, self.number)
    }

    fn over(&self, ending: Ending, around: &Around<'_>) -> Turn {
        // Whatever stays loaded after all is open for everybody again.
        if let Ending::Failed(_) = &ending {
            for key in self.operation.keys() {
                let loaded = around.server.find(&key);
                around.server.change(&mut |view| {
                    let status = view.get(&key).map(|world| &world.status);
                    let real = match (loaded, status) {
                        (Loaded::Open(number), Some(Status::Closing(_) | Status::Leaving(_))) => {
                            Status::Open(number)
                        }
                        (Loaded::Gone, Some(Status::Leaving(_))) => Status::Unloaded(Why::Empty),
                        (Loaded::Gone, Some(Status::Closing(_) | Status::Opening)) => {
                            Status::Unloaded(Why::ByHand)
                        }
                        _ => return,
                    };
                    view.set_status(&key, real);
                });
            }
        }
        let answer = match &ending {
            Ending::Done => self.operation.done(),
            Ending::Unopened(why) | Ending::Failed(why) => self.operation.failed(why.clone()),
        };
        Turn::Over(ending, answer)
    }

    /// What is left to do now that it is over.
    pub fn after(&self, around: &Around<'_>, ending: &Ending) -> After {
        let view = around.server.view();
        let mut loads = if self.is_resumed {
            loads(&view)
        } else {
            Vec::new()
        };
        let keys = self.operation.keys();
        loads.retain(|load| keys.contains(load.key()));
        let is_back = matches!(ending, Ending::Failed(_)) || !self.operation.stays_unloaded();
        for key in self.unloaded.iter().filter(|_| is_back) {
            let world = view.get(key);
            let is_away = |world: &&crate::view::World| matches!(world.status, Status::Unloaded(_));
            if let Some(world) = world.filter(is_away)
                && around.server.find(key) == Loaded::Gone
                && loads.iter().all(|load| load.key() != key)
            {
                loads.push(Load::new(key.clone(), &world.entry.name, Check::Skipped));
            }
        }
        After {
            loads,
            back: match (self.operation.back(), ending) {
                (Back::Spawn, Ending::Failed(_)) => Back::Place,
                (back, _) => back,
            },
            has_new_spawn: *ending == Ending::Done && self.operation.has_new_spawn(),
        }
    }

    fn again(&mut self, ticks: u64, why: Option<Message>) -> Turn {
        // Once is enough.
        let is_new = why.is_some() && why != self.said;
        let before = mem::replace(&mut self.said, why.clone());
        if why.is_none() {
            self.said = before;
        }
        Turn::Later {
            ticks,
            why: why.filter(|_| is_new),
        }
    }
}
