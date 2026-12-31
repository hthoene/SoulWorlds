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

mod clone;
mod create;
#[cfg(test)]
mod cut_tests;
mod delete;
mod displace;
mod import;
pub mod intent;
mod keeping;
mod load;
mod nbt;
pub mod order;
mod place;
mod purge;
mod queue;
mod regenerate;
mod remove;
mod removed;
mod restore;
mod run;
mod spot;
pub mod start;
mod unload;

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

use soulkit::message::Message;

pub use clone::{Clone as CloneWorld, Resets};
pub use create::Create;
pub use delete::{Delete, size};
pub use import::{Check, Import};
pub use load::Load;
pub(crate) use nbt::Tag;
pub use place::{Facts, Place, Places};
pub use purge::Purge;
pub use queue::{Busy, Queue, Turns, Weight};
pub use regenerate::{NewSeed, Regenerate};
pub use remove::Remove;
pub use restore::Restore;
pub use run::{After, Around, Far, Loaded, Run, Server, Turn};
pub use spot::Spot;
pub use unload::{People, Unload};

use crate::fields::{Fields, NotRead};
use crate::kept::Kept;
use crate::name::Key;
use crate::outside::Deed;
use crate::view::{Status, View, Why};
use crate::world::{Entry, Environment, Identity};

/// Every kind of operation.
const KINDS: &[Kind] = &[
    create::KIND,
    import::KIND,
    load::KIND,
    unload::KIND,
    remove::KIND,
    clone::KIND,
    regenerate::KIND,
    delete::KIND,
    restore::KIND,
    purge::KIND,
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

    /// All worlds no other operation gets meanwhile.
    fn keys(&self) -> Vec<Key> {
        vec![self.key().clone()]
    }

    /// The world the next steps are about, if it is not always the same.
    fn focus(&self, _past: Past, _is_resumed: bool) -> &Key {
        self.key()
    }

    /// The places besides that of the world it has to know about.
    fn spots(&self) -> Vec<Spot> {
        Vec::new()
    }

    /// What it does, for other plugins that are asked and told. `view` are the worlds before
    /// [`end`](Self::end).
    fn deed(&self, view: &View) -> Deed;

    /// What [`Step::Keep`] writes.
    fn keeps(&self) -> Option<&Kept> {
        None
    }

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

    /// What has to be known about a world before the server opens it.
    fn before_open(&self, _view: &mut View) {}

    /// Where the players who were sent away come back to once the world is there again.
    fn back(&self) -> Back {
        Back::Nowhere
    }

    /// Whether the world has a spawn now that nobody has looked at.
    fn has_new_spawn(&self) -> bool {
        false
    }

    /// Whether a world it has unloaded stays so when all is done.
    fn stays_unloaded(&self) -> bool {
        false
    }

    /// Whether a world it closes goes only because nobody is in it: whoever wants to go there waits.
    fn is_for_rest(&self) -> bool {
        false
    }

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

/// Where players come back to who were sent out of a world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Back {
    /// They stay where they are now.
    #[default]
    Nowhere,
    /// To its spawn, because it is another world inside.
    Spawn,
    /// To where they were.
    Place,
}

/// What is there when an operation asks for its next step.
#[derive(Clone, Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each says something of its own"
)]
pub struct Found {
    /// What is known about the world.
    pub entry: Option<Arc<Entry>>,
    /// Whether it is loaded.
    pub loaded: Loaded,
    /// What lies in its place.
    pub place: Place,
    /// What lies in the other places the operation has asked for.
    pub spots: Vec<Place>,
    /// The names of the players in it.
    pub people: Vec<Box<str>>,
    /// Whether somebody is on the way to it, which counts for a world that goes only because it is
    /// empty.
    pub is_needed: bool,
    /// Whether the players have been waited for long enough.
    pub is_late: bool,
    /// What has been done since the server started.
    pub past: Past,
    /// Whether it goes on from an intent an earlier run of the server has left.
    pub is_resumed: bool,
    /// Whether the server cannot copy a world while it is loaded, as it has just said.
    pub has_no_snapshot: bool,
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
    Close {
        /// Whether it will be saved.
        is_saved: bool,
    },
    /// The players in it are sent away.
    SendAway,
    /// The identity in the folder is taken out, so that the server gives a new one.
    Renumber,
    /// The server is asked to open the world.
    Open(Opening),
    /// The server is asked to close it.
    Unload {
        /// Whether what has changed since the last save is kept.
        is_saved: bool,
    },
    /// The folder is deleted for good.
    Delete,
    /// What is known about a world that goes is written down, so that it can come back.
    Keep,
    /// That is taken away again.
    Forget(u64),
    /// The folder of the world is copied, piece by piece.
    Copy {
        /// To this place.
        to: Spot,
        /// These files besides those that no copy gets.
        without: Vec<&'static str>,
    },
    /// The server copies the loaded world while it runs on, to the place of this new one.
    Snapshot(Key),
    /// The copy the server has made loses these files and gets its identity, which comes last: with
    /// it the copy is complete.
    Adopt {
        /// Its identity.
        identity: Option<Identity>,
        /// These files go.
        without: Vec<&'static str>,
    },
    /// A folder is renamed, in one step on the server's thread.
    Shift {
        /// From here.
        from: Spot,
        /// To here.
        to: Spot,
    },
    /// The folder of the world gets an identity and some files, whether it is there or not.
    Equip {
        /// Its identity.
        identity: Option<Identity>,
        /// Where these files come from.
        from: Option<Spot>,
        /// Their names.
        files: Vec<&'static str>,
        /// Where it goes.
        to: Spot,
    },
    /// Nothing to do until something has happened.
    Wait(Until),
    /// The tables are changed and written.
    Settle(Ending),
    /// Other plugins are told, and have heard it when the next step comes.
    Tell,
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
    /// What a new world gives its generator, a JSON object, or empty.
    pub generator_settings: Box<str>,
    /// Its seed, if one is known.
    pub seed: Option<i64>,
    /// Whether villages, temples and so on are made.
    pub has_structures: bool,
    /// Whether it must be there already.
    pub is_old: bool,
    /// The spawn of a new world, if none shall be searched.
    pub spawn: Option<Spawn>,
    /// Whether a new world gets a chest with some things for the beginning.
    pub has_bonus_chest: bool,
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

impl Spawn {
    fn write(&self, into: &mut Fields) {
        let [x, y, z] = self.at;
        into.put_numbers("spawn", &[x, y, z, self.pitch.into(), self.yaw.into()]);
    }

    fn read(fields: &Fields) -> Result<Option<Self>, NotRead> {
        let numbers = fields.numbers("spawn")?;
        Ok(match numbers.as_deref() {
            None => None,
            #[allow(
                clippy::cast_possible_truncation,
                reason = "it was written from an `f32`"
            )]
            Some(&[x, y, z, pitch, yaw]) => Some(Spawn {
                at: [x, y, z],
                pitch: pitch as f32,
                yaw: yaw as f32,
            }),
            Some(_) => return Err(NotRead::Missing("spawn")),
        })
    }
}

impl Opening {
    /// Opens a world that is there.
    fn old(entry: &Entry) -> Self {
        Self {
            environment: entry.environment,
            generator: entry.generator.clone(),
            generator_settings: entry.generator_settings.clone(),
            seed: entry.seed,
            has_structures: entry.has_structures,
            is_old: true,
            spawn: None,
            has_bonus_chest: false,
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
    /// [`Step::Unload`].
    Unload,
    /// [`Step::Delete`].
    Delete,
    /// [`Step::Settle`].
    Settle,
    /// [`Step::Strike`].
    Strike,
    /// [`Step::Keep`].
    Keep,
    /// [`Step::Forget`].
    Forget,
    /// [`Step::Copy`].
    Copy,
    /// [`Step::Shift`].
    Shift,
    /// [`Step::Equip`] or [`Step::Adopt`].
    Equip,
    /// [`Step::Tell`].
    Tell,
    /// [`Step::Snapshot`], once the copy is there.
    Snapshot,
}

/// The steps that are done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Past(u32);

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
            Self::Close { .. } => Did::Close,
            Self::SendAway => Did::SendAway,
            Self::Renumber => Did::Renumber,
            Self::Open(_) => Did::Open,
            Self::Unload { .. } => Did::Unload,
            Self::Delete => Did::Delete,
            Self::Settle(_) => Did::Settle,
            Self::Strike => Did::Strike,
            Self::Tell => Did::Tell,
            Self::Keep => Did::Keep,
            Self::Forget(_) => Did::Forget,
            Self::Copy { .. } => Did::Copy,
            Self::Shift { .. } => Did::Shift,
            Self::Equip { .. } | Self::Adopt { .. } => Did::Equip,
            Self::Snapshot(_) => Did::Snapshot,
            Self::Wait(_) | Self::End(_) => return None,
        })
    }

    /// Whether it changes a folder a backup may be reading.
    const fn waits_for_backup(&self) -> bool {
        matches!(
            self,
            Self::Renumber
                | Self::Delete
                | Self::Copy { .. }
                | Self::Shift { .. }
                | Self::Equip { .. }
                | Self::Snapshot(_)
                | Self::Adopt { .. }
        )
    }

    /// Whether it brings a world closer to being unloaded without a save, which the server does not do
    /// while it copies one.
    const fn waits_for_snapshot(&self) -> bool {
        matches!(
            self,
            Self::Close { is_saved: false } | Self::Unload { is_saved: false }
        )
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
            } else if !past.has(Did::Tell) && !matches!(ending, Ending::Failed(_)) {
                // As long as there is an intent, they are told again after a crash.
                Step::Tell
            } else if past.has(Did::Note) && !past.has(Did::Strike) {
                Step::Strike
            } else {
                step
            }
        }
        Step::Close { .. } | Step::SendAway | Step::Wait(_) => step,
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
    for key in operation.keys() {
        let name = view
            .get(&key)
            .map_or(key.short(), |world| &world.entry.name);
        if let Some(claim) = view.claims.of(name, &key) {
            let refused = Message::new("work.claimed").arg(Message::text(name));
            return Err(refused.arg(Message::text(&*claim.plugin)));
        }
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
