//! A world that shall go. It is kept for a while, or it goes for good.

use soulkit::message::Message;

use super::displace::{Displace, emptied};
use super::load::unknown;
use super::spot::vanished;
use super::{Around, Did, Ending, Found, Kind, Operation, Place, Spot, Step, Unload, Weight};
use crate::belongings::Belongings;
use crate::fields::{Fields, NotRead};
use crate::kept::{Kept, Reason};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::View;

pub(super) const KIND: Kind = Kind {
    word: "delete",
    read: Some(|fields| Ok(Box::new(Delete::read(fields)?))),
    #[cfg(test)]
    cases: tests::cases,
};

/// Takes a world away from its place. Its name is free then.
#[derive(Clone, Debug)]
pub struct Delete {
    unload: Unload,
    how: How,
    hours: u32,
}

#[derive(Clone, Debug)]
enum How {
    /// It is to be kept, and has no number yet.
    Keep,
    /// It is kept.
    Kept(Box<Displace>),
    /// Nothing of it stays.
    ForGood,
}

impl Delete {
    /// Deletes the world that is unloaded so, and keeps it for a while.
    pub const fn new(unload: Unload) -> Self {
        Self {
            unload,
            how: How::Keep,
            hours: 0,
        }
    }

    /// Deletes it at once and for good.
    #[must_use]
    pub fn for_good(mut self) -> Self {
        self.how = How::ForGood;
        self
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        let (key, name) = (fields.key("key")?, fields.text("name")?);
        let how = if fields.flag("for-good")? {
            How::ForGood
        } else {
            How::Kept(Box::new(Displace::read(fields)?))
        };
        Ok(Self {
            unload: Unload::new(key, name, super::People::Stay),
            how,
            hours: 0,
        })
    }
}

/// Refuses worlds whose folder nobody may take away.
pub(super) fn check_going(view: &View, unload: &Unload) -> Result<(), Message> {
    if view.get(unload.key()).is_none() {
        Err(unknown(unload.name()))
    } else if unload.key().is_main() {
        Err(Message::new("work.delete.main"))
    } else {
        Ok(())
    }
}

/// The same for what only the server knows.
pub(super) fn check_configured(around: &Around<'_>, key: &Key) -> Result<(), Message> {
    if around.server.is_configured(key) {
        Err(Message::new("work.delete.configured").arg(Message::text(key.short())))
    } else {
        Ok(())
    }
}

impl Operation for Delete {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        self.unload.key()
    }

    fn spots(&self) -> Vec<Spot> {
        match &self.how {
            How::Kept(displace) => vec![displace.spot()],
            How::Keep | How::ForGood => Vec::new(),
        }
    }

    fn keeps(&self) -> Option<&Kept> {
        match &self.how {
            How::Kept(displace) => Some(&displace.kept),
            How::Keep | How::ForGood => None,
        }
    }

    fn deed(&self, view: &View) -> Deed {
        let kept = self.keeps();
        // After a crash the tables may have lost it already.
        let world = kept.map(|kept| World::from(&kept.entry));
        Deed {
            kept: kept.map(|kept| kept.number),
            ..Deed::new(
                What::Delete,
                world.unwrap_or_else(|| World::of(view, self.key())),
            )
        }
    }

    fn weight(&self) -> Weight {
        Weight::Heavy
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        check_going(view, &self.unload)
    }

    fn prepare(&mut self, around: &Around<'_>, view: &View) -> Result<(), Message> {
        check_configured(around, self.key())?;
        let world = view
            .get(self.key())
            .ok_or_else(|| unknown(self.unload.name()))?;
        if matches!(self.how, How::ForGood) {
            around.movable(self.key(), &self.unload.name)?;
            return Ok(());
        }
        let unload = self.unload.clone();
        let displace = Displace::new(around, view, unload, &world.entry, Reason::Deleted)?;
        self.hours = view.settings.deleted_worlds.keep_for;
        self.how = How::Kept(Box::new(displace));
        Ok(())
    }

    fn next(&self, found: &Found) -> Step {
        if let (How::Kept(displace), Some(there)) = (&self.how, found.spots.first()) {
            if let Some(why) = &found.failed {
                let back = displace.back(found, there);
                return back.unwrap_or_else(|| Step::End(Ending::Failed(why.clone())));
            }
            let on = displace.next(found, there);
            return on.unwrap_or(Step::End(Ending::Done));
        }
        if let Some(why) = &found.failed {
            return Step::End(Ending::Failed(why.clone()));
        }
        if let Some(step) = emptied(&self.unload, found) {
            step
        } else if found.place != Place::Empty {
            Step::Delete
        } else if found.past.has(Did::Delete) || found.is_resumed {
            Step::End(Ending::Done)
        } else {
            Step::End(Ending::Failed(vanished(&self.unload.name)))
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        if *ending != Ending::Done {
            return;
        }
        if let How::Kept(displace) = &self.how {
            displace.end(view);
        } else if let Some(world) = view.get(self.key()) {
            let entry = world.entry.clone();
            Belongings::of(view, &entry).leave(view, &entry);
        }
        view.take(self.key());
    }

    fn write(&self, into: &mut Fields) {
        into.put("key", self.key().as_str());
        into.put("name", &self.unload.name);
        into.put_flag("for-good", matches!(self.how, How::ForGood));
        if let How::Kept(displace) = &self.how {
            displace.write(into);
        }
    }

    fn done(&self) -> Message {
        let How::Kept(displace) = &self.how else {
            return Message::new("work.delete.gone").arg(self.unload.name());
        };
        let kept = &displace.kept;
        let done = Message::new(if self.hours == 0 {
            // It goes on after a crash, and the setting is not looked at then.
            "work.delete.kept"
        } else {
            "work.delete.done"
        });
        let back = Message::typed(format!("/worlds restore #{}", kept.number));
        let done = done.arg(self.unload.name()).arg(size(kept.bytes)).arg(back);
        if self.hours == 0 {
            done
        } else {
            done.arg(self.hours)
        }
    }

    fn failed(&self, why: Message) -> Message {
        Message::new("work.delete.failed")
            .arg(self.unload.name())
            .arg(why)
    }
}

/// A size as people read it.
pub fn size(bytes: u64) -> Message {
    let units = [("GB", 1_000_000_000), ("MB", 1_000_000), ("KB", 1000)];
    let unit = units.into_iter().find(|&(_, unit)| bytes >= unit);
    let (word, unit) = unit.unwrap_or(("B", 1));
    let number = match u8::try_from(bytes / (unit / 10).max(1)) {
        Ok(tenths) if unit > 1 && tenths < 100 => Message::decimal(f64::from(tenths) / 10.0, 1),
        _ => Message::count(bytes / unit),
    };
    Message::join([number, Message::text(format!(" {word}"))])
}

#[cfg(test)]
mod tests {
    use super::super::People;
    use super::super::cut_tests::{Case, key};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![
            Case {
                name: "delete",
                operation: || {
                    Box::new(Delete::new(Unload::new(
                        key("lobby"),
                        "lobby",
                        People::Leave,
                    )))
                },
            },
            Case {
                name: "delete what is not loaded",
                operation: || {
                    Box::new(Delete::new(Unload::new(key("mine"), "mine", People::Leave)))
                },
            },
            Case {
                name: "delete for good",
                operation: || {
                    let unload = Unload::new(key("lobby"), "lobby", People::Leave);
                    Box::new(Delete::new(unload).for_good())
                },
            },
        ]
    }

    #[test]
    fn sizes_are_short() {
        for (bytes, text) in [
            (0, "0 B"),
            (999, "999 B"),
            (1500, "1.5 KB"),
            (12_345_678, "12 MB"),
            (5_000_000_000, "5.0 GB"),
        ] {
            let shown = size(bytes).render(&|_| None);
            assert_eq!(shown, text);
        }
    }
}
