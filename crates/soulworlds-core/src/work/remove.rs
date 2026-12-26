//! A world that shall not be known any more, while its folder stays.

use std::io;

use soulkit::message::Message;

use super::load::unknown;
use super::{Around, Ending, Found, Kind, Operation, People, Step, Unload, Weight, removed};
use crate::fields::{Fields, NotRead};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::View;

pub(super) const KIND: Kind = Kind {
    word: "remove",
    read: Some(|fields| Ok(Box::new(Remove::read(fields)?))),
    #[cfg(test)]
    cases: tests::cases,
};

/// Unloads a world and forgets it. What was known about it is kept for a later import.
#[derive(Clone, Debug)]
pub struct Remove {
    unload: Unload,
    stays_loaded: bool,
}

impl Remove {
    /// Forgets the world that is unloaded so.
    pub const fn new(unload: Unload) -> Self {
        let stays_loaded = false;
        Self {
            unload,
            stays_loaded,
        }
    }

    /// Forgets the world with this key and leaves it loaded.
    pub fn only_forget(key: Key, name: &str) -> Self {
        Self {
            unload: Unload::new(key, name, People::Stay),
            stays_loaded: true,
        }
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        // The server has just started, so nobody is in it, and a world in an intent is not loaded.
        // One the server loads by itself stays.
        Ok(Self::only_forget(fields.key("key")?, fields.text("name")?))
    }
}

impl Operation for Remove {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        self.unload.key()
    }

    fn deed(&self, view: &View) -> Deed {
        Deed::new(What::Remove, World::of(view, self.key()))
    }

    fn weight(&self) -> Weight {
        Weight::Light
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        if view.get(self.key()).is_none() {
            Err(unknown(self.unload.name()))
        } else if self.key().is_main() {
            Err(Message::new("work.remove.main"))
        } else {
            Ok(())
        }
    }

    fn prepare(&mut self, around: &Around<'_>, _view: &View) -> Result<(), Message> {
        if around.server.is_configured(self.key()) {
            let name = Message::text(self.key().short());
            return Err(Message::new("work.remove.configured").arg(name));
        }
        Ok(())
    }

    fn next(&self, found: &Found) -> Step {
        if self.stays_loaded {
            Step::End(Ending::Done)
        } else {
            self.unload.next(found)
        }
    }

    fn files(&self, around: &Around<'_>, view: &View) -> io::Result<()> {
        // After a crash the tables may have lost it already.
        match view.get(self.key()) {
            Some(world) => removed::keep(around, &world.entry),
            None => Ok(()),
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        if *ending == Ending::Done {
            view.take(self.key());
        }
    }

    fn write(&self, into: &mut Fields) {
        into.put("key", self.key().as_str());
        into.put("name", &self.unload.name);
    }

    fn done(&self) -> Message {
        Message::new("work.remove.done").arg(self.unload.name())
    }

    fn failed(&self, why: Message) -> Message {
        let failed = Message::new("work.remove.failed");
        failed.arg(self.unload.name()).arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cut_tests::{Case, key};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![
            Case {
                name: "remove",
                operation: || {
                    let unload = Unload::new(key("lobby"), "lobby", People::Leave);
                    Box::new(Remove::new(unload))
                },
            },
            Case {
                name: "remove what is not loaded",
                operation: || {
                    let unload = Unload::new(key("mine"), "mine", People::Leave);
                    Box::new(Remove::new(unload))
                },
            },
            Case {
                name: "forget",
                operation: || Box::new(Remove::only_forget(key("mine"), "mine")),
            },
        ]
    }
}
