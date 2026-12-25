//! Work on worlds, as steps that can be cut off at any moment.
//!
//! An [`Operation`] says what is to become of a world. [`next`] says which [`Step`] comes next after
//! what is [found](Found), and nothing else decides it: a [`Run`] asks after each step, and so does
//! the next start after a crash. What has to be finished then stands in an
//! [`intent`] on the disk before a world or a folder is touched.
//!
//! ```text
//! asked -> check, prepare -> steps without trace -> intent -> begin -> steps -> tables -> intent gone
//! ```
//!
//! A new operation is one file here, with what it is tried with in its tests, and one line in
//! `KINDS`. Queue, crash safety, progress and the test that cuts it off everywhere come with that.

mod create;
#[cfg(test)]
mod cut_tests;
mod import;
pub mod intent;
mod load;
mod nbt;
mod place;
mod queue;
mod remove;
mod removed;
mod run;
pub mod start;
mod unload;

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

use soulkit::message::Message;

pub use create::Create;
pub use import::{Check, Import};
pub use load::Load;
pub use place::{Place, Places};
pub use queue::{Busy, Queue, Turns, Weight};
pub use remove::Remove;
pub use run::{Around, Loaded, Run, Server, Turn};
pub use unload::{People, Unload};

use crate::name::Key;
use crate::view::{Status, View, Why};
use crate::world::{Entry, Environment};
use intent::{Fields, NotRead};

/// Every kind of operation.
const KINDS: &[Kind] = &[
    create::KIND,
    import::KIND,
    load::KIND,
    unload::KIND,
    remove::KIND,
];

/// Reads an operation from its intent.
type Read = fn(&Fields) -> Result<Box<dyn Operation>, NotRead>;

/// A kind of operation.
#[derive(Debug)]
pub struct Kind {
    /// Its word in intents.
    word: &'static str,
    /// Reads it from an intent. `None`: it has none, since nothing has to be finished after a crash.
    read: Option<Read>,
    /// What the test that cuts it off tries.
    #[cfg(test)]
    cases: fn() -> Vec<cut_tests::Case>,
}

/// What is to become of a world.
pub trait Operation: Debug + Send {
    /// Its kind.
    fn kind(&self) -> &'static Kind;

    /// The world. No other operation gets it meanwhile.
    fn key(&self) -> &Key;

    /// What it may run beside.
    fn weight(&self) -> Weight;

    /// Whether it can be done at all, by what is in memory. Asked when somebody wants it and again
    /// when its turn comes.
    fn check(&self, view: &View) -> Result<(), Message>;

    /// Looks at the disk before it begins, and refuses what would fail later. Touches files.
    fn prepare(&mut self, _around: &Around<'_>, _view: &View) -> Result<(), Message> {
        Ok(())
    }

    /// What comes next after what is found. Everything about the intent and the tables is up to
    /// [`next`].
    fn next(&self, found: &Found) -> Step;

    /// What others see from now on. Done again after a crash.
    fn begin(&self, _view: &mut View) {}

    /// Writes files of its own at the end, before the tables. Done again after a crash.
    fn files(&self, _around: &Around<'_>, _view: &View) -> io::Result<()> {
        Ok(())
    }

    /// Brings the tables to its end. Done again after a crash.
    fn end(&self, ending: &Ending, view: &mut View);

    /// Writes into an intent what `Kind::read` needs.
    fn write(&self, _into: &mut Fields) {}

    /// What the sender is told when it is done.
    fn done(&self) -> Message;

    /// What the sender is told when it is not, for this reason.
    fn failed(&self, why: Message) -> Message;
}

/// What is there when an operation asks for its next step.
#[derive(Clone, Debug, Default)]
pub struct Found {
    /// What is known about the world.
    pub entry: Option<Arc<Entry>>,
    /// Whether it is loaded.
    pub loaded: Loaded,
    /// What lies in its place.
    pub place: Place,
    /// The names of the players in it.
    pub people: Vec<Box<str>>,
    /// Whether the players have been waited for long enough.
    pub is_late: bool,
    /// What has been done since the server started.
    pub past: Past,
    /// Whether it goes on from an intent an earlier run of the server has left.
    pub is_resumed: bool,
    /// Why the last attempt has failed.
    pub failed: Option<Message>,
}

/// One step.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// The intent goes to the disk.
    Note,
    /// What others see changes.
    Begin,
    /// Nobody comes into the world any more.
    Close,
    /// The players in it are sent away.
    SendAway,
    /// The identity in the folder is taken out, so that the server gives a new one.
    Renumber,
    /// The server is asked to open the world.
    Open(Opening),
    /// The spawn of the open world gets its direction, which the server takes only then.
    Aim(Spawn),
    /// The server is asked to close it.
    Unload {
        /// Whether what has changed since the last save is kept.
        is_saved: bool,
    },
    /// The folder is deleted for good.
    Delete,
    /// Nothing to do until something has happened.
    Wait(Until),
    /// The tables are changed and written.
    Settle(Ending),
    /// The intent goes.
    Strike,
    /// Nothing is left to do.
    End(Ending),
}

/// What an operation waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// The world is open.
    Open,
    /// The last player has left.
    Empty,
    /// The server does not know the world any more, and nothing writes into its folder.
    Gone,
}

/// How an operation ends.
#[derive(Clone, Debug, PartialEq)]
pub enum Ending {
    /// As asked.
    Done,
    /// The world is there and known, but cannot be opened, for this reason.
    Unopened(Message),
    /// It was taken back, for this reason.
    Failed(Message),
}

/// How the server opens a world.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// What kind of world it is.
    pub environment: Environment,
    /// Its generator, empty for the game's own.
    pub generator: Box<str>,
    /// Its seed, if one is known.
    pub seed: Option<i64>,
    /// Whether villages, temples and so on are made.
    pub has_structures: bool,
    /// Whether it must be there already.
    pub is_old: bool,
    /// The spawn of a new world, if none shall be searched.
    pub spawn: Option<Spawn>,
}

/// Where a new world begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spawn {
    /// The place.
    pub at: [f64; 3],
    /// How far down one looks, in degrees.
    pub pitch: f32,
    /// Where one looks, in degrees.
    pub yaw: f32,
}

impl Opening {
    /// Opens a world that is there.
    fn old(entry: &Entry) -> Self {
        Self {
            environment: entry.environment,
            generator: entry.generator.clone(),
            seed: entry.seed,
            has_structures: entry.has_structures,
            is_old: true,
            spawn: None,
        }
    }
}

/// A step that is remembered once it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// [`Step::Note`].
    Note,
    /// [`Step::Begin`].
    Begin,
    /// [`Step::Close`].
    Close,
    /// [`Step::SendAway`].
    SendAway,
    /// [`Step::Renumber`].
    Renumber,
    /// [`Step::Open`].
    Open,
    /// [`Step::Aim`].
    Aim,
    /// [`Step::Unload`].
    Unload,
    /// [`Step::Delete`].
    Delete,
    /// [`Step::Settle`].
    Settle,
    /// [`Step::Strike`].
    Strike,
}

/// The steps that are done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Past(u16);

impl Past {
    /// Whether a step is done.
    pub const fn has(self, did: Did) -> bool {
        self.0 & 1 << did as u16 != 0
    }

    const fn add(&mut self, did: Did) {
        self.0 |= 1 << did as u16;
    }
}

impl Step {
    /// What to remember of it.
    const fn did(&self) -> Option<Did> {
        Some(match self {
            Self::Note => Did::Note,
            Self::Begin => Did::Begin,
            Self::Close => Did::Close,
            Self::SendAway => Did::SendAway,
            Self::Renumber => Did::Renumber,
            Self::Open(_) => Did::Open,
            Self::Aim(_) => Did::Aim,
            Self::Unload { .. } => Did::Unload,
            Self::Delete => Did::Delete,
            Self::Settle(_) => Did::Settle,
            Self::Strike => Did::Strike,
            Self::Wait(_) | Self::End(_) => return None,
        })
    }

    /// Whether it changes a folder a backup may be reading.
    const fn waits_for_backup(&self) -> bool {
        matches!(self, Self::Renumber | Self::Delete)
    }
}

/// What comes next, whether the server has just been asked or starts after a crash.
///
/// The operation decides about its world. Around that, the intent is written before anything that
/// needs one, and at the end the tables come before the intent goes.
pub fn next(operation: &dyn Operation, found: &Found) -> Step {
    let past = found.past;
    let has_intent = operation.kind().read.is_some();
    let step = operation.next(found);
    // Without an intent nothing may happen that needs one.
    let note = || match &found.failed {
        Some(why) => Step::End(Ending::Failed(why.clone())),
        None => Step::Note,
    };
    match &step {
        Step::End(ending) => {
            let has_begun = past.has(Did::Note) || past.has(Did::Begin);
            if !past.has(Did::Settle) && (has_begun || !matches!(ending, Ending::Failed(_))) {
                if has_intent && !past.has(Did::Note) {
                    note()
                } else {
                    Step::Settle(ending.clone())
                }
            } else if past.has(Did::Note) && !past.has(Did::Strike) {
                Step::Strike
            } else {
                step
            }
        }
        Step::Close | Step::SendAway | Step::Wait(_) => step,
        _ if has_intent && !past.has(Did::Note) => note(),
        _ if !past.has(Did::Begin) => Step::Begin,
        _ => step,
    }
}

/// What every operation is refused for.
pub fn check(operation: &dyn Operation, view: &View) -> Result<(), Message> {
    if view.is_closed {
        return Err(Message::new("work.closed"));
    }
    operation.check(view)
}

/// The name a world is shown by in answers.
fn shown(entry: &Entry) -> Message {
    Message::text(&*entry.name)
}

/// Says that a world cannot be opened, and why.
fn cannot_open(view: &mut View, key: &Key, why: &Message) {
    let why = Why::Failed(Arc::new(why.clone()));
    // Nobody misses it if it is not known any more.
    view.set_status(key, Status::Unloaded(why));
}
