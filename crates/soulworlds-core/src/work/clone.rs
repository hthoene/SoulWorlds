//! A copy of a world under another name.

use soulkit::message::Message;

use super::delete::size;
use super::displace::emptied;
use super::load::unknown;
use super::spot::{BORDER, RULES};
use super::{
    Around, Back, Did, Ending, Found, Kind, Loaded, Opening, Operation, Past, Place, Spot, Step,
    Unload, Until, Weight, cannot_open, shown,
};
use crate::fields::{Fields, NotRead};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::View;
use crate::world::Entry;
use crate::world::property::Properties;

pub(super) const KIND: Kind = Kind {
    word: "clone",
    read: Some(|fields| Ok(Box::new(Clone::read(fields)?))),
    #[cfg(test)]
    cases: tests::cases,
};

/// What the server leaves free on the disk when it copies a loaded world, in bytes.
const RESERVE: u64 = 1 << 30;

/// What a copy, or a world that is made anew, does not take over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Resets {
    /// The properties.
    pub config: bool,
    /// The game rules.
    pub rules: bool,
    /// The world border.
    pub border: bool,
}

impl Resets {
    pub(super) fn write(self, into: &mut Fields) {
        into.put_flag("reset-rules", self.rules);
        into.put_flag("reset-border", self.border);
    }

    pub(super) fn read(fields: &Fields) -> Result<Self, NotRead> {
        Ok(Self {
            // It stands in the entry.
            config: false,
            rules: fields.flag("reset-rules")?,
            border: fields.flag("reset-border")?,
        })
    }
}

/// Copies a world. The server does that with a loaded one, which runs on; any other is copied file by
/// file, and a loaded one the server cannot copy is unloaded for that.
#[derive(core::clone::Clone, Debug)]
pub struct Clone {
    unload: Unload,
    /// The copy.
    entry: Entry,
    resets: Resets,
    is_own: bool,
}

impl Clone {
    /// Copies a world to one with this name. `unload` is how it is unloaded if it has to be.
    pub fn new(unload: Unload, name: &str, key: Key, resets: Resets) -> Self {
        let entry = Entry::new(name, key, crate::world::Environment::Normal);
        Self {
            unload,
            entry,
            resets,
            is_own: false,
        }
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        let (key, name) = (fields.key("from")?, fields.text("from-name")?);
        Ok(Self {
            unload: Unload::new(key, name, super::People::Stay),
            entry: fields.entry("world")?,
            // Older versions did not write them: there the copy had lost these files by the time it was
            // in its place.
            resets: Resets::read(fields).unwrap_or_default(),
            is_own: fields.flag("own-folder")?,
        })
    }

    fn home(&self) -> Spot {
        Spot::Home {
            key: self.entry.key.clone(),
            is_own: self.is_own,
        }
    }

    fn part(&self) -> Spot {
        Spot::Copy(self.entry.key.clone())
    }

    /// The next step to leave nothing of the copy behind.
    fn back(&self, found: &Found, why: &Message) -> Step {
        let from = if found.spots.iter().any(|part| *part != Place::Empty) {
            self.part()
        } else if Self::is_about_copy(found.past, found.is_resumed) && found.place != Place::Empty {
            Spot::There(self.entry.key.clone())
        } else {
            return Step::End(Ending::Failed(why.clone()));
        };
        let to = Spot::Going;
        Step::Shift { from, to }
    }

    /// The copy comes to its place in one step, and from then on everything is about it.
    const fn is_about_copy(past: Past, is_resumed: bool) -> bool {
        is_resumed || past.has(Did::Shift) || past.has(Did::Snapshot)
    }

    /// The files the copy does not get.
    fn without(&self) -> Vec<&'static str> {
        let all = [(RULES, self.resets.rules), (BORDER, self.resets.border)];
        let without = all.into_iter().filter(|(_, is_reset)| *is_reset);
        without.map(|(file, _)| file).collect()
    }
}

impl Operation for Clone {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        &self.entry.key
    }

    fn keys(&self) -> Vec<Key> {
        vec![self.entry.key.clone(), self.unload.key().clone()]
    }

    fn focus(&self, past: Past, is_resumed: bool) -> &Key {
        if Self::is_about_copy(past, is_resumed) {
            &self.entry.key
        } else {
            self.unload.key()
        }
    }

    fn spots(&self) -> Vec<Spot> {
        vec![self.part()]
    }

    fn deed(&self, view: &View) -> Deed {
        Deed {
            from: Some(World::of(view, self.unload.key())),
            ..Deed::new(What::Clone, World::from(&self.entry))
        }
    }

    fn weight(&self) -> Weight {
        Weight::Heavy
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        if let Some(there) = view.get(&self.entry.key) {
            Err(Message::new("work.create.exists").arg(shown(&there.entry)))
        } else if view.get(self.unload.key()).is_none() {
            Err(unknown(self.unload.name()))
        } else {
            Ok(())
        }
    }

    fn prepare(&mut self, around: &Around<'_>, view: &View) -> Result<(), Message> {
        let source = view
            .get(self.unload.key())
            .ok_or_else(|| unknown(self.unload.name()))?;
        let source = &source.entry;
        around.expect_empty(self.key(), &self.entry.name)?;
        let (folder, target, reserve) = if around.server.find(&source.key) == Loaded::Gone {
            let (folder, _) = around.movable(&source.key, &source.name)?;
            (Some(folder), &around.places.own, 0)
        } else {
            let folder = around.folder(&source.key);
            (folder, &around.places.level, RESERVE)
        };
        let folder = folder.as_deref();
        self.is_own = folder.is_some_and(|folder| around.is_own(&source.key, folder));
        if reserve == 0 && around.places.home(self.key(), self.is_own).is_none() {
            return Err(Message::new("work.folder.no-space").arg(shown(&self.entry)));
        }
        let bytes = folder.map_or(Ok(0), |folder| around.measure(folder))?;
        if let Some(room) = around.server.room(target)
            && room < bytes.saturating_add(reserve)
        {
            let refused = if room < bytes {
                Message::new("work.clone.room")
            } else {
                Message::new("work.clone.reserve")
            };
            return Err(refused.arg(size(bytes)).arg(size(room)));
        }
        let mut entry = Entry::clone(source);
        entry.made = Some(around.server.now());
        entry.key.clone_from(&self.entry.key);
        entry.name.clone_from(&self.entry.name);
        // The server would make one from its name, the same for each copy that ever has this name.
        entry.identity = Some(around.server.draw());
        if self.resets.config {
            entry.properties = Properties::default();
        }
        self.entry = entry;
        Ok(())
    }

    fn before_open(&self, view: &mut View) {
        if view.get(&self.entry.key).is_none() {
            view.put(self.entry.clone());
        }
    }

    fn back(&self) -> Back {
        Back::Place
    }

    fn next(&self, found: &Found) -> Step {
        let is_about_copy = Self::is_about_copy(found.past, found.is_resumed);
        let is_whole = matches!(found.place, Place::World { .. } | Place::Unfinished(_));
        // The server has given its copy another one, and nobody has opened that yet.
        let is_adopted = match &found.place {
            Place::World { identity, .. } => *identity == self.entry.identity,
            _ => true,
        };
        if let Some(why) = &found.failed {
            return if is_about_copy && is_whole && is_adopted && found.is_resumed {
                // The server may have died after somebody had built there.
                Step::End(Ending::Unopened(why.clone()))
            } else {
                self.back(found, why)
            };
        }
        if is_about_copy {
            if !is_whole {
                // The server has died while it was copied, and the source has changed since.
                return self.back(found, &Message::new("work.clone.cut"));
            }
            return match found.loaded {
                Loaded::Open(_) => Step::End(Ending::Done),
                Loaded::Gone if !is_adopted && !found.past.has(Did::Equip) => Step::Adopt {
                    identity: self.entry.identity,
                    without: self.without(),
                },
                Loaded::Gone if !found.past.has(Did::Open) => Step::Open(Opening::old(&self.entry)),
                Loaded::Gone | Loaded::Opening => Step::Wait(Until::Open),
            };
        }
        if let Loaded::Open(_) = found.loaded {
            if !found.has_no_snapshot {
                return Step::Snapshot(self.entry.key.clone());
            }
            if self.unload.key().is_main() {
                return Step::End(Ending::Failed(Message::new("work.clone.main")));
            }
        }
        if let Some(step) = emptied(&self.unload, found) {
            return step;
        }
        if found.past.has(Did::Copy) && !found.past.has(Did::Equip) {
            return Step::Equip {
                identity: self.entry.identity,
                from: None,
                files: Vec::new(),
                to: self.part(),
            };
        }
        if found.past.has(Did::Copy) {
            return Step::Shift {
                from: self.part(),
                to: self.home(),
            };
        }
        Step::Copy {
            to: self.part(),
            without: self.without(),
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        match ending {
            Ending::Done => self.before_open(view),
            Ending::Unopened(why) => {
                self.before_open(view);
                cannot_open(view, &self.entry.key, why);
            }
            Ending::Failed(_) => drop(view.take(&self.entry.key)),
        }
    }

    fn write(&self, into: &mut Fields) {
        into.put("from", self.unload.key().as_str());
        into.put("from-name", &self.unload.name);
        into.put_flag("own-folder", self.is_own);
        self.resets.write(into);
        into.put_entry("world", &self.entry);
    }

    fn done(&self) -> Message {
        let done = Message::new("work.clone.done");
        done.arg(shown(&self.entry)).arg(self.unload.name())
    }

    fn failed(&self, why: Message) -> Message {
        let failed = Message::new("work.clone.failed");
        failed.arg(self.unload.name()).arg(why)
    }
}

#[cfg(test)]
mod tests {
    use super::super::People;
    use super::super::cut_tests::{Case, key};
    use super::*;

    fn clone(from: &str, resets: Resets) -> Box<dyn Operation> {
        let unload = Unload::new(key(from), from, People::Leave);
        Box::new(Clone::new(unload, "Twin", key("twin"), resets))
    }

    pub fn cases() -> Vec<Case> {
        vec![
            Case {
                name: "clone",
                operation: || clone("mine", Resets::default()),
            },
            Case {
                name: "clone what is loaded",
                operation: || {
                    let resets = Resets {
                        config: true,
                        rules: true,
                        border: true,
                    };
                    clone("lobby", resets)
                },
            },
        ]
    }
}
