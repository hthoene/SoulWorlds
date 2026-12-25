//! A new world.

use soulkit::message::Message;

use super::intent::{Fields, NotRead};
use super::{
    Around, Did, Ending, Found, Kind, Loaded, Opening, Operation, Place, Spawn, Step, Until,
    Weight, cannot_open, shown,
};
use crate::name::Key;
use crate::view::View;
use crate::world::Entry;

pub(super) const KIND: Kind = Kind {
    word: "create",
    read: Some(|fields| Ok(Box::new(Create::read(fields)?))),
    #[cfg(test)]
    cases: tests::cases,
};

/// Makes a world in an empty place.
#[derive(Clone, Debug)]
pub struct Create {
    entry: Entry,
    seed: i64,
    spawn: Option<Spawn>,
}

impl Create {
    /// A world like this. If the entry has no seed it gets `drawn`, a number nobody has chosen; it
    /// stands in the intent, so that the world is the same after a crash.
    pub fn new(mut entry: Entry, drawn: i64) -> Self {
        let seed = *entry.seed.get_or_insert(drawn);
        Self {
            entry,
            seed,
            spawn: None,
        }
    }

    /// Its spawn, which is not searched then.
    #[must_use]
    pub const fn spawn(mut self, spawn: Option<Spawn>) -> Self {
        self.spawn = spawn;
        self
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        let entry = fields.entry("world")?;
        let seed = entry.seed.ok_or(NotRead::Missing("seed"))?;
        let numbers = fields.numbers("spawn")?;
        let spawn = match numbers.as_deref() {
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
        };
        Ok(Self { entry, seed, spawn })
    }
}

impl Operation for Create {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.entry.key
    }

    fn weight(&self) -> Weight {
        Weight::Creating
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        match view.get(&self.entry.key) {
            Some(there) => Err(Message::new("work.create.exists").arg(shown(&there.entry))),
            None => Ok(()),
        }
    }

    fn prepare(&mut self, around: &Around<'_>, _view: &View) -> Result<(), Message> {
        if around.server.find(self.key()) != Loaded::Gone {
            return Err(Message::new("work.create.exists").arg(shown(&self.entry)));
        }
        match around.look(self.key())? {
            // The server could not finish what is there, so nobody has built in it, and it begins anew.
            Place::Empty | Place::Unfinished(_) => Ok(()),
            Place::Other(path) | Place::World { path, .. } => {
                let path = Message::text(path.display().to_string());
                Err(Message::new("work.create.folder").arg(path))
            }
        }
    }

    fn next(&self, found: &Found) -> Step {
        let has_tried = found.past.has(Did::Open);
        if let Some(why) = &found.failed {
            let is_world = matches!(found.place, Place::World { .. });
            return if is_world && found.is_resumed {
                // The server may have died after somebody had built there.
                Step::End(Ending::Unopened(why.clone()))
            } else if has_tried && found.place != Place::Empty && !found.past.has(Did::Delete) {
                Step::Delete
            } else {
                Step::End(Ending::Failed(why.clone()))
            };
        }
        match found.loaded {
            Loaded::Open(_) => match self.spawn {
                Some(spawn) if spawn.pitch != 0.0 && !found.past.has(Did::Aim) => Step::Aim(spawn),
                _ => Step::End(Ending::Done),
            },
            Loaded::Gone if !has_tried => Step::Open(Opening {
                seed: Some(self.seed),
                is_old: false,
                spawn: self.spawn,
                ..Opening::old(&self.entry)
            }),
            Loaded::Gone | Loaded::Opening => Step::Wait(Until::Open),
        }
    }

    fn begin(&self, view: &mut View) {
        // After a crash the tables may have it already, with what has changed since.
        if view.get(&self.entry.key).is_none() {
            view.put(self.entry.clone());
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        self.begin(view);
        match ending {
            Ending::Done => {}
            Ending::Unopened(why) => cannot_open(view, &self.entry.key, why),
            Ending::Failed(_) => drop(view.take(&self.entry.key)),
        }
    }

    fn write(&self, into: &mut Fields) {
        into.put_entry("world", &self.entry);
        if let Some(Spawn { at, pitch, yaw }) = self.spawn {
            let [x, y, z] = at;
            into.put_numbers("spawn", &[x, y, z, pitch.into(), yaw.into()]);
        }
    }

    fn done(&self) -> Message {
        Message::new("work.create.done").arg(shown(&self.entry))
    }

    fn failed(&self, why: Message) -> Message {
        let failed = Message::new("work.create.failed");
        failed.arg(shown(&self.entry)).arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cut_tests::{Case, entry};
    use super::*;

    pub const SPAWN: Spawn = Spawn {
        at: [1.0, 70.0, 2.0],
        pitch: 30.0,
        yaw: 90.0,
    };

    pub fn cases() -> Vec<Case> {
        vec![Case {
            name: "create",
            operation: || Box::new(Create::new(entry("new"), 5).spawn(Some(SPAWN))),
        }]
    }
}
