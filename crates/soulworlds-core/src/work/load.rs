//! A world that is known and not loaded.

use soulkit::message::Message;

use super::import::Check;
use super::{
    Around, Did, Ending, Found, Kind, Loaded, Opening, Operation, Place, Step, Until, Weight,
    cannot_open,
};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::{Status, View};

pub(super) const KIND: Kind = Kind {
    word: "load",
    read: None,
    #[cfg(test)]
    cases: tests::cases,
};

/// Loads a world. After a crash nothing is left to do: the start loads what shall be loaded.
#[derive(Clone, Debug)]
pub struct Load {
    key: Key,
    name: Box<str>,
    check: Check,
}

impl Load {
    /// The world with this key; its name is for answers.
    pub fn new(key: Key, name: &str, check: Check) -> Self {
        let name = name.into();
        Self { key, name, check }
    }

    fn name(&self) -> Message {
        Message::text(&*self.name)
    }
}

/// What to say about a world somebody has named and nobody knows any more.
pub(super) fn unknown(name: Message) -> Message {
    Message::new("work.unknown").arg(name)
}

impl Operation for Load {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.key
    }

    fn deed(&self, view: &View) -> Deed {
        Deed::new(What::Load, World::of(view, self.key()))
    }

    fn weight(&self) -> Weight {
        Weight::Opening
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        match view.get(&self.key).map(|world| &world.status) {
            None => Err(unknown(self.name())),
            Some(Status::Unloaded(_)) => Ok(()),
            // Another plugin does that.
            Some(Status::Closing(_) | Status::Leaving(_)) => {
                Err(Message::new("work.load.closing").arg(self.name()))
            }
            Some(Status::Opening | Status::Open(_)) => {
                Err(Message::new("work.load.loaded").arg(self.name()))
            }
        }
    }

    fn prepare(&mut self, around: &Around<'_>, view: &View) -> Result<(), Message> {
        let Some(world) = view.get(&self.key) else {
            return Err(unknown(self.name()));
        };
        if self.check == Check::Skipped || around.server.find(&self.key) != Loaded::Gone {
            return Ok(());
        }
        match around.look(&self.key)? {
            // The server completes one it had not finished.
            Place::World { .. } | Place::Unfinished(_) => around.expect_kind(&world.entry),
            place => Err(around.no_world(&world.entry, &place)),
        }
    }

    fn next(&self, found: &Found) -> Step {
        if let Some(why) = &found.failed {
            return Step::End(Ending::Failed(why.clone()));
        }
        match (found.loaded, &found.entry) {
            (Loaded::Open(_), _) => Step::End(Ending::Done),
            (_, None) => Step::End(Ending::Failed(unknown(self.name()))),
            (Loaded::Gone, Some(entry)) if !found.past.has(Did::Open) => {
                Step::Open(Opening::old(entry))
            }
            (Loaded::Gone | Loaded::Opening, _) => Step::Wait(Until::Open),
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        if let Ending::Failed(why) | Ending::Unopened(why) = ending {
            cannot_open(view, &self.key, why);
        }
    }

    fn done(&self) -> Message {
        Message::new("work.load.done").arg(self.name())
    }

    fn failed(&self, why: Message) -> Message {
        Message::new("work.load.failed").arg(self.name()).arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cut_tests::{Case, key};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![Case {
            name: "load",
            operation: || Box::new(Load::new(key("mine"), "mine", Check::Folder)),
        }]
    }
}
