//! A world that is loaded and shall not be any more.

use soulkit::message::Message;

use super::load::unknown;
use super::{Did, Ending, Found, Kind, Loaded, Operation, Step, Until, Weight};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::{Status, View, Why};

pub(super) const KIND: Kind = Kind {
    word: "unload",
    read: None,
    #[cfg(test)]
    cases: tests::cases,
};

/// What happens to players who are in a world that is to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum People {
    /// The world stays.
    Stay,
    /// They are sent away first.
    Leave,
}

/// Unloads a world, which stays known. After a crash nothing is left to do: it is not loaded.
#[derive(Clone, Debug)]
pub struct Unload {
    key: Key,
    pub(super) name: Box<str>,
    people: People,
    is_saved: bool,
    why: Why,
}

impl Unload {
    /// The world with this key, saved, because an operator says so; its name is for answers.
    pub fn new(key: Key, name: &str, people: People) -> Self {
        Self {
            key,
            name: name.into(),
            people,
            is_saved: true,
            why: Why::ByHand,
        }
    }

    /// Drops what has changed since the world was saved last.
    #[must_use]
    pub const fn without_saving(mut self) -> Self {
        self.is_saved = false;
        self
    }

    /// For another reason.
    #[must_use]
    pub fn because(mut self, why: Why) -> Self {
        self.why = why;
        self
    }

    pub(super) fn name(&self) -> Message {
        Message::text(&*self.name)
    }
}

impl Operation for Unload {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.key
    }

    fn deed(&self, view: &View) -> Deed {
        Deed::new(What::Unload, World::of(view, self.key()))
    }

    fn weight(&self) -> Weight {
        Weight::Light
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        let status = view.get(&self.key).map(|world| &world.status);
        match status {
            None => Err(unknown(self.name())),
            _ if self.key.is_main() => Err(Message::new("work.unload.main")),
            Some(Status::Unloaded(_)) => Err(Message::new("work.unload.gone").arg(self.name())),
            Some(_) => Ok(()),
        }
    }

    fn stays_unloaded(&self) -> bool {
        true
    }

    fn is_for_rest(&self) -> bool {
        self.why == Why::Empty
    }

    fn next(&self, found: &Found) -> Step {
        if found.loaded == Loaded::Gone {
            return Step::End(Ending::Done);
        }
        if let Some(why) = &found.failed {
            return Step::End(Ending::Failed(why.clone()));
        }
        let past = found.past;
        let names = || Message::listed(found.people.iter().map(|name| Message::text(&**name)));
        if past.has(Did::Unload) {
            Step::Wait(Until::Gone)
        } else if found.loaded == Loaded::Opening {
            Step::Wait(Until::Open)
        } else if self.people == People::Stay && !found.people.is_empty() {
            let refused = Message::new("work.unload.people").arg(self.name());
            Step::End(Ending::Failed(refused.arg(names())))
        } else if found.is_needed {
            Step::End(Ending::Failed(Message::new("work.unload.needed")))
        } else if !past.has(Did::Close) {
            Step::Close {
                is_saved: self.is_saved,
            }
        } else if found.people.is_empty() {
            Step::Unload {
                is_saved: self.is_saved,
            }
        } else if found.is_late {
            let stuck = Message::new("work.unload.stuck").arg(names());
            Step::End(Ending::Failed(stuck))
        } else if past.has(Did::SendAway) {
            Step::Wait(Until::Empty)
        } else {
            Step::SendAway
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        if *ending == Ending::Done {
            // It may not be known any more.
            view.set_status(&self.key, Status::Unloaded(self.why.clone()));
        }
    }

    fn done(&self) -> Message {
        Message::new("work.unload.done").arg(self.name())
    }

    fn failed(&self, why: Message) -> Message {
        Message::new("work.unload.failed").arg(self.name()).arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cut_tests::{Case, key};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![Case {
            name: "unload",
            operation: || Box::new(Unload::new(key("lobby"), "lobby", People::Leave)),
        }]
    }
}
