//! A world whose folder is there, but which nobody knows.

use std::io;

use soulkit::message::Message;

use super::{
    Around, Did, Ending, Found, Kind, Loaded, Opening, Operation, Place, Step, Until, Weight,
    removed, shown,
};
use crate::fields::{Fields, NotRead};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::View;
use crate::world::{Entry, Identity};

pub(super) const KIND: Kind = Kind {
    word: "import",
    read: Some(|fields| Ok(Box::new(Import::read(fields)?))),
    #[cfg(test)]
    cases: tests::cases,
};

/// Whether a folder is looked at before the server opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// It has to hold a world of the kind somebody has named.
    Folder,
    /// The server decides.
    Skipped,
}

/// Takes in a world that lies in its place.
#[derive(Clone, Debug)]
pub struct Import {
    entry: Entry,
    check: Check,
    /// The identity in the folder, if another world has it. The folder is a copy then.
    taken: Option<Identity>,
}

impl Import {
    /// A world like this. If it was removed before, it gets its old properties.
    pub const fn new(entry: Entry, check: Check) -> Self {
        Self {
            entry,
            check,
            taken: None,
        }
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        Ok(Self {
            entry: fields.entry("world")?,
            check: Check::Skipped,
            taken: fields.identity("taken")?,
        })
    }
}

impl Operation for Import {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.entry.key
    }

    fn deed(&self, _: &View) -> Deed {
        Deed::new(What::Import, World::from(&self.entry))
    }

    fn weight(&self) -> Weight {
        Weight::Opening
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        match view.get(&self.entry.key) {
            Some(there) => Err(Message::new("work.import.known").arg(shown(&there.entry))),
            None => Ok(()),
        }
    }

    fn prepare(&mut self, around: &Around<'_>, view: &View) -> Result<(), Message> {
        let identity = match around.look(self.key())? {
            Place::World { identity, .. } => identity,
            // The server completes one it had not finished.
            Place::Unfinished(_) => None,
            // It may lie where only the server finds it.
            _ if self.check == Check::Skipped => None,
            place => return Err(around.no_world(&self.entry, &place)),
        };
        if self.check == Check::Folder {
            around.expect_kind(&self.entry)?;
        }
        // One that is loaded has its identity rightly.
        if around.server.find(self.key()) == Loaded::Gone {
            let has = |world: &crate::view::World| world.entry.identity == identity;
            self.taken = identity.filter(|_| view.worlds().iter().any(has));
        }
        if let Some(old) = removed::read(around, self.key())
            && old.environment == self.entry.environment
            && (old.identity.is_none() || old.identity == identity)
        {
            self.entry.name = old.name;
            if self.entry.generator.is_empty() {
                self.entry.generator = old.generator;
                self.entry.generator_settings = old.generator_settings;
            }
            self.entry.properties = old.properties;
            self.entry.meta = old.meta;
        }
        // The server gives a copy one of its own.
        self.entry.identity = identity.filter(|_| self.taken.is_none());
        Ok(())
    }

    fn has_new_spawn(&self) -> bool {
        true
    }

    fn next(&self, found: &Found) -> Step {
        if let Some(why) = &found.failed {
            return Step::End(Ending::Failed(why.clone()));
        }
        let is_copy = |place: &Place| match place {
            Place::World { identity, .. } => identity.is_some() && *identity == self.taken,
            _ => false,
        };
        match found.loaded {
            Loaded::Open(_) => Step::End(Ending::Done),
            Loaded::Gone if !found.past.has(Did::Open) => {
                if is_copy(&found.place) {
                    Step::Renumber
                } else {
                    Step::Open(Opening::old(&self.entry))
                }
            }
            Loaded::Gone | Loaded::Opening => Step::Wait(Until::Open),
        }
    }

    fn begin(&self, view: &mut View) {
        if view.get(&self.entry.key).is_none() {
            view.put(self.entry.clone());
        }
    }

    fn files(&self, around: &Around<'_>, _view: &View) -> io::Result<()> {
        // It is known again.
        removed::forget(around, self.key())
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        match ending {
            Ending::Done | Ending::Unopened(_) => self.begin(view),
            Ending::Failed(_) => drop(view.take(&self.entry.key)),
        }
    }

    fn write(&self, into: &mut Fields) {
        into.put_entry("world", &self.entry);
        if let Some(taken) = self.taken {
            into.put("taken", &taken.to_string());
        }
    }

    fn done(&self) -> Message {
        Message::new("work.import.done").arg(shown(&self.entry))
    }

    fn failed(&self, why: Message) -> Message {
        let failed = Message::new("work.import.failed");
        failed.arg(shown(&self.entry)).arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cut_tests::{Case, entry};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![
            Case {
                name: "import",
                operation: || Box::new(Import::new(entry("found"), Check::Folder)),
            },
            Case {
                name: "import a copy",
                operation: || Box::new(Import::new(entry("copy"), Check::Folder)),
            },
            Case {
                name: "import what was removed",
                operation: || Box::new(Import::new(entry("gone"), Check::Folder)),
            },
        ]
    }
}
