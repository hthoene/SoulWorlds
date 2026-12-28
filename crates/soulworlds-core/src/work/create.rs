//! A new world.

use soulkit::message::Message;

use super::{
    Around, Did, Ending, Found, Kind, Loaded, Opening, Operation, Place, Spawn, Step, Until,
    Weight, cannot_open, shown,
};
use crate::fields::{Fields, NotRead};
use crate::name::Key;
use crate::outside::{Deed, What, World};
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
    has_bonus_chest: bool,
}

const BONUS_CHEST: &str = "bonus-chest";

impl Create {
    /// A world like this. If the entry has no seed it gets `drawn`, a number nobody has chosen; it
    /// stands in the intent, so that the world is the same after a crash.
    pub fn new(mut entry: Entry, drawn: i64) -> Self {
        let seed = *entry.seed.get_or_insert(drawn);
        Self {
            entry,
            seed,
            spawn: None,
            has_bonus_chest: false,
        }
    }

    /// Its spawn, which is not searched then.
    #[must_use]
    pub const fn spawn(mut self, spawn: Option<Spawn>) -> Self {
        self.spawn = spawn;
        self
    }

    /// Whether it gets a chest with some things for the beginning.
    #[must_use]
    pub const fn bonus_chest(mut self, has: bool) -> Self {
        self.has_bonus_chest = has;
        self
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        let entry = fields.entry("world")?;
        let seed = entry.seed.ok_or(NotRead::Missing("seed"))?;
        let spawn = Spawn::read(fields)?;
        // An intent of an earlier version does not have it.
        let has_bonus_chest = fields.flag(BONUS_CHEST).unwrap_or(false);
        Ok(Self {
            entry,
            seed,
            spawn,
            has_bonus_chest,
        })
    }
}

impl Operation for Create {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.entry.key
    }

    fn deed(&self, _: &View) -> Deed {
        Deed::new(What::Create, World::from(&self.entry))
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
        around.expect_empty(self.key(), &self.entry.name)?;
        self.entry.made = Some(around.server.now());
        Ok(())
    }

    fn has_new_spawn(&self) -> bool {
        self.spawn.is_none()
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
            Loaded::Open(_) => Step::End(Ending::Done),
            Loaded::Gone if !has_tried => Step::Open(Opening {
                seed: Some(self.seed),
                is_old: false,
                spawn: self.spawn,
                has_bonus_chest: self.has_bonus_chest,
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
        if let Some(spawn) = &self.spawn {
            spawn.write(into);
        }
        if self.has_bonus_chest {
            into.put_flag(BONUS_CHEST, true);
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
            operation: || {
                let create = Create::new(entry("new"), 5).spawn(Some(SPAWN));
                Box::new(create.bonus_chest(true))
            },
        }]
    }
}
