//! A kept world that shall go for good.

use soulkit::message::Message;

use super::delete::size;
use super::{Did, Ending, Found, Kind, Operation, Place, Spot, Step, Weight};
use crate::kept::Kept;
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::View;

pub(super) const KIND: Kind = Kind {
    word: "purge",
    // Its one step is done or not.
    read: None,
    #[cfg(test)]
    cases: tests::cases,
};

/// Takes a kept world out of the list. Its files are deleted afterwards.
#[derive(Clone, Debug)]
pub struct Purge {
    key: Key,
    number: u64,
    what: Message,
    bytes: u64,
}

impl Purge {
    /// This one.
    pub fn new(kept: &Kept) -> Option<Self> {
        Some(Self {
            key: Kept::place(kept.number)?,
            number: kept.number,
            what: kept.shown(),
            bytes: kept.bytes,
        })
    }
}

/// What to say about a number nothing is kept under any more.
pub(super) fn not_kept(what: Message) -> Message {
    Message::new("work.kept.gone").arg(what)
}

impl Operation for Purge {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.key
    }

    fn spots(&self) -> Vec<Spot> {
        vec![Spot::Record(self.number)]
    }

    fn deed(&self, view: &View) -> Deed {
        let kept = view.kept.find(self.number);
        let world = kept.map(|kept| World::from(&kept.entry));
        let world = world.unwrap_or_else(|| World::of(view, &self.key));
        Deed {
            back: kept.map(|kept| (kept.number, kept.reason)),
            ..Deed::new(What::Purge, world)
        }
    }

    fn weight(&self) -> Weight {
        Weight::Light
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        match view.kept.find(self.number) {
            Some(_) => Ok(()),
            None => Err(not_kept(self.what.clone())),
        }
    }

    fn next(&self, found: &Found) -> Step {
        if let Some(why) = &found.failed {
            Step::End(Ending::Failed(why.clone()))
        } else if found.past.has(Did::Shift) || found.spots.iter().all(|spot| *spot == Place::Empty)
        {
            Step::End(Ending::Done)
        } else {
            Step::Shift {
                from: Spot::Record(self.number),
                to: Spot::Going,
            }
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        if *ending == Ending::Done {
            view.kept.remove(self.number);
        }
    }

    fn done(&self) -> Message {
        let done = Message::new("work.purge.done");
        done.arg(self.what.clone()).arg(size(self.bytes))
    }

    fn failed(&self, why: Message) -> Message {
        Message::new("work.purge.failed")
            .arg(self.what.clone())
            .arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::cut_tests::{Case, kept};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![Case {
            name: "purge",
            operation: || Box::new(Purge::new(&kept(5)).unwrap()),
        }]
    }
}
