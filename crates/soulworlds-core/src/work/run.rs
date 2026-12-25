//! Carries out an operation, one step after the other.

use std::fmt;
use std::io;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use soulkit::folders::Disk;
use soulkit::message::Message;

use super::place::{Place, Places, failed};
use super::{
    Did, Ending, Found, Opening, Operation, Past, Spawn, Step, Until, check, intent, next,
};
use crate::name::Key;
use crate::view::{Status, View, WorldNumber};

/// How long players have to leave a world that is to go: loading screens end sooner.
const PATIENCE: Duration = Duration::from_secs(10);
/// Ticks until something is tried again that has failed: a full disk, a file somebody repairs.
const AGAIN: u64 = 100;
/// Ticks between two looks whether a backup is over.
const BACKUP: u64 = 20;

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
    /// Sets the spawn of an open world, with its pitch, soon.
    fn aim(&self, key: &Key, spawn: Spawn);
    /// Asks it to unload one. How that ends shows later.
    fn unload(&self, key: &Key, is_saved: bool) -> Result<(), String>;
    /// Deletes one that is not loaded.
    fn delete(&self, key: &Key) -> Result<(), String>;
    /// The names of the players in one.
    fn people(&self, key: &Key) -> Vec<Box<str>>;
    /// Sends them away. They leave one by one.
    fn send_away(&self, key: &Key);
    /// Whether the server's own settings name this world, so that it is loaded at every start.
    fn is_configured(&self, key: &Key) -> bool;
    /// Whether a backup reads the worlds.
    fn is_backing_up(&self) -> bool;
    /// The worlds.
    fn view(&self) -> Arc<View>;
    /// Changes them.
    fn change(&self, edit: &mut dyn FnMut(&mut View));
    /// Writes them. When it answers, they are on the disk.
    fn save(&self) -> io::Result<()>;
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
pub struct Run {
    operation: Box<dyn Operation>,
    /// That of its intent.
    number: u64,
    past: Past,
    is_resumed: bool,
    failed: Option<Message>,
    loaded: Loaded,
    place: Place,
    /// Whether the last step was to wait.
    is_waiting: bool,
    /// When the players were sent away.
    sent: Option<Duration>,
    said: Option<Message>,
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
    /// Nothing. This is the answer, and how it has ended.
    Over(Ending, Message),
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
            is_waiting: false,
            sent: None,
            said: None,
        }
    }

    /// What it does.
    pub fn operation(&self) -> &dyn Operation {
        &*self.operation
    }

    /// Does the next step. `failed` is why the server could not do what it was asked for, once it
    /// has said so; `now` is any clock that goes on. Touches files.
    pub fn turn(&mut self, around: &Around<'_>, failed: Option<Message>, now: Duration) -> Turn {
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
        match step {
            Step::Wait(until) => {
                let names = found.people.iter().map(|name| Message::text(&**name));
                let why = (until == Until::Empty)
                    .then(|| Message::new("work.leaving").arg(Message::listed(names)));
                self.again(1, why)
            }
            Step::End(ending) => self.over(ending, around, found.loaded),
            step => self.do_step(&step, around, &found, now),
        }
    }

    fn look(
        &mut self,
        around: &Around<'_>,
        has_news: bool,
        now: Duration,
    ) -> Result<Found, Message> {
        let key = self.operation.key();
        let loaded = around.server.find(key);
        // While it waits, only that can change what lies there.
        if !self.is_waiting || has_news || loaded != self.loaded {
            self.place = around.look(key)?;
        }
        self.loaded = loaded;
        let people = match loaded {
            Loaded::Open(_) => around.server.people(key),
            Loaded::Gone | Loaded::Opening => Vec::new(),
        };
        let view = around.server.view();
        Ok(Found {
            entry: view.get(key).map(|world| Arc::clone(&world.entry)),
            loaded,
            place: self.place.clone(),
            people,
            is_late: self.sent.is_some_and(|sent| now >= sent + PATIENCE),
            past: self.past,
            is_resumed: self.is_resumed,
            failed: self.failed.clone(),
        })
    }

    fn do_step(&mut self, step: &Step, around: &Around<'_>, found: &Found, now: Duration) -> Turn {
        let work = around.places.work();
        let done = match step {
            Step::Settle(_) | Step::Strike => {
                // It has to come to its end, so this is tried until it works.
                if let Err(error) = self.finish(step, around) {
                    return self.again(AGAIN, Some(failed(&around.places.own)(error)));
                }
                Ok(())
            }
            Step::Note => {
                let noted =
                    intent::write(around.disk, around.places, self.number, self.operation());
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
            _ => self.ask(step, around, found.loaded, now),
        };
        if let Err(why) = done {
            self.failed = Some(match self.failed.take() {
                // Taking it back has failed as well.
                Some(first) => Message::join([first, Message::text(" "), why]),
                None => why,
            });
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

    /// The steps that change only what is in memory, here or in the server.
    fn ask(
        &mut self,
        step: &Step,
        around: &Around<'_>,
        loaded: Loaded,
        now: Duration,
    ) -> Result<(), Message> {
        let (server, key) = (around.server, self.operation.key());
        let said = |what: Result<(), String>| what.map_err(Message::text);
        match step {
            Step::Begin => server.change(&mut |view| self.operation.begin(view)),
            Step::Close => {
                if let Loaded::Open(number) = loaded {
                    server.change(&mut |view| {
                        view.set_status(key, Status::Closing(number));
                    });
                }
            }
            Step::SendAway => {
                server.send_away(key);
                self.sent = Some(now);
            }
            Step::Open(how) => {
                server.change(&mut |view| {
                    view.set_status(key, Status::Opening);
                });
                return said(server.open(key, how));
            }
            Step::Aim(spawn) => server.aim(key, *spawn),
            Step::Unload { is_saved } => return said(server.unload(key, *is_saved)),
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
    fn finish(&self, step: &Step, around: &Around<'_>) -> io::Result<()> {
        if let Step::Settle(ending) = step {
            if !matches!(ending, Ending::Failed(_)) {
                self.operation.files(around, &around.server.view())?;
            }
            let end = &mut |view: &mut View| self.operation.end(ending, view);
            around.server.change(end);
            // What others see alone needs no file.
            if self.operation.kind().read.is_some() {
                around.server.save()?;
            }
            return Ok(());
        }
        intent::strike(around.disk, around.places, self.number)
    }

    fn over(&self, ending: Ending, around: &Around<'_>, loaded: Loaded) -> Turn {
        let key = self.operation.key();
        // It stays loaded after all, so it is open for everybody again.
        if let (Ending::Failed(_), Loaded::Open(number)) = (&ending, loaded) {
            around.server.change(&mut |view| {
                let status = view.get(key).map(|world| &world.status);
                if matches!(status, Some(Status::Closing(_))) {
                    view.set_status(key, Status::Open(number));
                }
            });
        }
        let answer = match &ending {
            Ending::Done => self.operation.done(),
            Ending::Unopened(why) | Ending::Failed(why) => self.operation.failed(why.clone()),
        };
        Turn::Over(ending, answer)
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
