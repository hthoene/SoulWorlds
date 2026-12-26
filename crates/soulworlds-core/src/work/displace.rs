//! A world that has to leave its place and is kept: the first half of deleting, making anew and
//! exchanging.

use super::spot::{Spot, vanished};
use super::{Around, Did, Ending, Found, Loaded, Place, Step, Unload};
use crate::belongings::Belongings;
use crate::fields::{Fields, NotRead};
use crate::kept::{Kept, Reason};
use crate::view::View;
use crate::world::Entry;
use soulkit::message::Message;

/// A world on its way into `deleted/`.
#[derive(Clone, Debug)]
pub(super) struct Displace {
    unload: Unload,
    pub(super) kept: Kept,
}

impl Displace {
    /// Looks at the world and gives it a number. Refuses what would fail later.
    pub(super) fn new(
        around: &Around<'_>,
        view: &View,
        unload: Unload,
        entry: &Entry,
        reason: Reason,
    ) -> Result<Self, Message> {
        let (folder, _) = around.movable(&entry.key, &entry.name)?;
        let kept = Kept {
            number: around.next_number()?,
            reason,
            belongings: Belongings::of(view, entry),
            since: around.server.now(),
            bytes: around.measure(&folder)?,
            was_loaded: around.server.find(&entry.key) != Loaded::Gone,
            has_own_folder: around.is_own(&entry.key, &folder),
            is_damaged: false,
            entry: entry.clone(),
        };
        Ok(Self { unload, kept })
    }

    pub(super) fn write(&self, into: &mut Fields) {
        into.put("leaves", &self.kept.to_text());
    }

    pub(super) fn read(fields: &Fields) -> Result<Self, NotRead> {
        let kept = Kept::from_text(fields.text("leaves")?)?;
        // The server has just started, so nobody is in it.
        let unload = Unload::new(
            kept.entry.key.clone(),
            &kept.entry.name,
            super::People::Stay,
        );
        Ok(Self { unload, kept })
    }

    /// Where it goes.
    pub(super) const fn spot(&self) -> Spot {
        Spot::Kept(self.kept.number)
    }

    /// Where it comes from.
    pub(super) fn home(&self) -> Spot {
        Spot::Home {
            key: self.kept.entry.key.clone(),
            is_own: self.kept.has_own_folder,
        }
    }

    /// The next step on its way, until it has left. `there` is what lies where it goes.
    pub(super) fn next(&self, found: &Found, there: &Place) -> Option<Step> {
        if *there != Place::Empty {
            return None;
        }
        let gone = emptied(&self.unload, found);
        if gone.is_some() {
            return gone;
        }
        Some(if found.place == Place::Empty {
            Step::End(Ending::Failed(vanished(&self.kept.entry.name)))
        } else if found.past.has(Did::Keep) {
            Step::Shift {
                from: self.home(),
                to: self.spot(),
            }
        } else {
            Step::Keep
        })
    }

    /// The next step on its way back, until everything is as before. Nothing else may be in its place.
    pub(super) fn back(&self, found: &Found, there: &Place) -> Option<Step> {
        if *there != Place::Empty {
            Some(Step::Shift {
                from: self.spot(),
                to: self.home(),
            })
        } else if found.past.has(Did::Keep) && !found.past.has(Did::Forget) {
            Some(Step::Forget(self.kept.number))
        } else {
            None
        }
    }

    /// Brings the tables to its end.
    pub(super) fn end(&self, view: &mut View) {
        self.kept.belongings.leave(view, &self.kept.entry);
        view.kept.add(self.kept.clone());
    }
}

/// The next step until a world is not loaded any more.
pub(super) fn emptied(unload: &Unload, found: &Found) -> Option<Step> {
    use super::Operation as _;

    match unload.next(found) {
        Step::End(Ending::Done) => None,
        step => Some(step),
    }
}
