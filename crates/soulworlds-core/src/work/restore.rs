//! A kept world that comes back, perhaps under another name or in the place of one that is there.

use std::io;

use soulkit::message::Message;

use super::delete::{check_configured, check_going};
use super::displace::Displace;
use super::purge::not_kept;
use super::{
    Around, Back, Did, Ending, Found, Kind, Loaded, Opening, Operation, Place, Spot, Step, Unload,
    Until, Weight, shown,
};
use crate::belongings::Belongings;
use crate::fields::{Fields, NotRead};
use crate::kept::{Kept, Reason};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::View;
use crate::world::{Entry, Identity};

pub(super) const KIND: Kind = Kind {
    word: "restore",
    read: Some(|fields| Ok(Box::new(Restore::read(fields)?))),
    #[cfg(test)]
    cases: tests::cases,
};

/// Brings a kept world back.
#[derive(Clone, Debug)]
pub struct Restore {
    kept: Kept,
    /// What stands for it while this goes on.
    place: Key,
    /// The world as it will be.
    entry: Entry,
    /// The world that is there now and goes in exchange.
    present: Option<Unload>,
    leaves: Option<Box<Displace>>,
    /// Its identity, if another world has it now. It gets one of its own then.
    taken: Option<Identity>,
    is_opened: bool,
}

impl Restore {
    /// Brings it back under its former name.
    pub fn new(kept: &Kept) -> Option<Self> {
        Some(Self {
            place: Kept::place(kept.number)?,
            entry: kept.entry.clone(),
            present: None,
            leaves: None,
            taken: None,
            is_opened: kept.was_loaded,
            kept: kept.clone(),
        })
    }

    /// Under another name.
    #[must_use]
    pub fn called(mut self, name: &str, key: Key) -> Self {
        self.entry.name = name.into();
        self.entry.key = key;
        self
    }

    /// In the place of the world that is unloaded so, which is kept instead.
    #[must_use]
    pub fn instead_of(mut self, present: Unload) -> Self {
        self.present = Some(present);
        self
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        let kept = Kept::from_text(fields.text("comes")?)?;
        let leaves = fields
            .text("leaves")
            .is_ok()
            .then(|| Displace::read(fields));
        Ok(Self {
            place: Kept::place(kept.number).ok_or(NotRead::Missing("number"))?,
            entry: fields.entry("world")?,
            present: None,
            leaves: leaves.transpose()?.map(Box::new),
            taken: fields.identity("taken")?,
            is_opened: fields.flag("opened")?,
            kept,
        })
    }

    fn home(&self) -> Spot {
        Spot::Home {
            key: self.entry.key.clone(),
            is_own: self.kept.has_own_folder,
        }
    }

    const fn spot(&self) -> Spot {
        Spot::Kept(self.kept.number)
    }

    /// What is still to do once it is in its place.
    fn arrive(&self, found: &Found) -> Step {
        let identity = match &found.place {
            Place::World { identity, .. } => *identity,
            _ => None,
        };
        if found.loaded == Loaded::Gone && !found.past.has(Did::Open) {
            if identity.is_some() && identity == self.taken {
                return Step::Renumber;
            }
            // An attempt to bring it back has given it another one, and it could not be opened then.
            let is_lost = self.taken.is_none()
                && self.entry.identity.is_some()
                && identity != self.entry.identity;
            if is_lost && matches!(found.place, Place::World { .. }) && !found.past.has(Did::Equip)
            {
                return Step::Equip {
                    identity: self.entry.identity,
                    from: None,
                    files: Vec::new(),
                    to: self.home(),
                };
            }
        }
        match found.loaded {
            Loaded::Open(_) => Step::End(Ending::Done),
            _ if !self.is_opened => Step::End(Ending::Done),
            Loaded::Gone if !found.past.has(Did::Open) => Step::Open(Opening::old(&self.entry)),
            Loaded::Gone | Loaded::Opening => Step::Wait(Until::Open),
        }
    }
}

impl Operation for Restore {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.entry.key
    }

    fn keys(&self) -> Vec<Key> {
        vec![self.entry.key.clone(), self.place.clone()]
    }

    fn spots(&self) -> Vec<Spot> {
        let leaves = self.leaves.iter().map(|leaves| leaves.spot());
        std::iter::once(self.spot()).chain(leaves).collect()
    }

    fn keeps(&self) -> Option<&Kept> {
        self.leaves.as_ref().map(|leaves| &leaves.kept)
    }

    fn deed(&self, _: &View) -> Deed {
        let what = if self.leaves.is_some() {
            What::Exchange
        } else {
            What::Restore
        };
        Deed {
            from: Some(World::from(&self.kept.entry)),
            left: self.keeps().map(|kept| World::from(&kept.entry)),
            kept: self.keeps().map(|kept| kept.number),
            back: Some((self.kept.number, self.kept.reason)),
            ..Deed::new(what, World::from(&self.entry))
        }
    }

    fn weight(&self) -> Weight {
        Weight::Heavy
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        if view.kept.find(self.kept.number).is_none() {
            return Err(not_kept(self.kept.shown()));
        }
        self.kept.belongings.check(view)?;
        match (&self.present, view.get(self.key())) {
            (Some(present), _) => check_going(view, present),
            (None, Some(there)) => Err(Message::new("work.create.exists").arg(shown(&there.entry))),
            (None, None) => Ok(()),
        }
    }

    fn prepare(&mut self, around: &Around<'_>, view: &View) -> Result<(), Message> {
        if around
            .places
            .home(self.key(), self.kept.has_own_folder)
            .is_none()
        {
            return Err(Message::new("work.folder.no-space").arg(shown(&self.entry)));
        }
        let folder = around.places.spot(&self.spot());
        let mut identity = match around.look_at(&folder)? {
            Place::World { identity, .. } => identity,
            Place::Unfinished(_) => None,
            Place::Empty | Place::Other(_) => return Err(not_kept(self.kept.shown())),
        };
        if let Some(present) = &self.present {
            check_configured(around, self.key())?;
            let there = view.get(self.key());
            let there = there.ok_or_else(|| super::load::unknown(present.name()))?;
            let present = present.clone();
            let leaves = Displace::new(around, view, present, &there.entry, Reason::Exchanged)?;
            self.is_opened |= leaves.kept.was_loaded;
            self.leaves = Some(Box::new(leaves));
        } else {
            around.expect_empty(self.key(), &self.entry.name)?;
        }
        identity = self.kept.entry.identity.or(identity);
        let others = view.worlds().iter();
        let mut others = others.filter(|world| world.entry.key != self.entry.key);
        self.taken = identity.filter(|_| others.any(|world| world.entry.identity == identity));
        self.entry.identity = identity.filter(|_| self.taken.is_none());
        if let Some(leaves) = &mut self.leaves
            && leaves.kept.entry.identity.is_some()
            && leaves.kept.entry.identity == self.entry.identity
        {
            // The old state of the same world: what belongs to it stays.
            leaves.kept.belongings = Belongings::default();
        }
        Ok(())
    }

    fn before_open(&self, view: &mut View) {
        view.put(self.entry.clone());
    }

    fn back(&self) -> Back {
        Back::Spawn
    }

    fn next(&self, found: &Found) -> Step {
        let there = |at: usize| found.spots.get(at).unwrap_or(&Place::Empty);
        let has_left = *there(0) == Place::Empty;
        if let Some(why) = &found.failed {
            // Nothing is deleted on the way back, whoever may have been in it meanwhile.
            if has_left && found.place != Place::Empty {
                return Step::Shift {
                    from: self.home(),
                    to: self.spot(),
                };
            }
            let leaves = self.leaves.as_ref();
            let back = leaves.and_then(|leaves| leaves.back(found, there(1)));
            return back.unwrap_or_else(|| Step::End(Ending::Failed(why.clone())));
        }
        if has_left {
            return if found.place == Place::Empty {
                Step::End(Ending::Failed(not_kept(self.kept.shown())))
            } else {
                self.arrive(found)
            };
        }
        let leaves = self.leaves.as_ref();
        let leaves = leaves.and_then(|leaves| leaves.next(found, there(1)));
        leaves.unwrap_or_else(|| Step::Shift {
            from: self.spot(),
            to: self.home(),
        })
    }

    fn files(&self, around: &Around<'_>, _view: &View) -> io::Result<()> {
        around.forget(self.kept.number)
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        if let Ending::Failed(_) = ending {
            match &self.leaves {
                Some(leaves) => view.put(leaves.kept.entry.clone()),
                None => drop(view.take(self.key())),
            }
            return;
        }
        if let Some(leaves) = &self.leaves {
            leaves.end(view);
        }
        // Once it is open, more may be known about it.
        let is_known = view
            .get(self.key())
            .is_some_and(super::super::view::World::is_open);
        if !is_known {
            view.put(self.entry.clone());
        }
        let back = view.get(self.key()).map(|world| world.entry.clone());
        let back = back.as_deref().unwrap_or(&self.entry);
        self.kept.belongings.come_back(view, back);
        view.kept.remove(self.kept.number);
    }

    fn write(&self, into: &mut Fields) {
        into.put("comes", &self.kept.to_text());
        into.put_entry("world", &self.entry);
        into.put_flag("opened", self.is_opened);
        if let Some(taken) = self.taken {
            into.put("taken", &taken.to_string());
        }
        if let Some(leaves) = &self.leaves {
            leaves.write(into);
        }
    }

    fn done(&self) -> Message {
        let Some(leaves) = &self.leaves else {
            let done = Message::new(if self.is_opened {
                "work.restore.done"
            } else {
                "work.restore.unloaded"
            });
            return done.arg(shown(&self.entry));
        };
        let back = Message::typed(format!("/worlds restore #{}", leaves.kept.number));
        Message::new("work.restore.exchanged")
            .arg(shown(&self.entry))
            .arg(back)
    }

    fn failed(&self, why: Message) -> Message {
        Message::new("work.restore.failed")
            .arg(self.kept.shown())
            .arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::People;
    use super::super::cut_tests::{Case, kept, key};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![
            Case {
                name: "restore",
                operation: || Box::new(Restore::new(&kept(5)).unwrap()),
            },
            Case {
                name: "restore under another name",
                operation: || {
                    Box::new(
                        Restore::new(&kept(5))
                            .unwrap()
                            .called("Other", key("other")),
                    )
                },
            },
            Case {
                name: "exchange",
                operation: || {
                    let present = Unload::new(key("lobby"), "lobby", People::Leave);
                    Box::new(Restore::new(&kept(6)).unwrap().instead_of(present))
                },
            },
            Case {
                name: "restore what another world is now",
                operation: || Box::new(Restore::new(&kept(7)).unwrap().called("back", key("back"))),
            },
        ]
    }
}
