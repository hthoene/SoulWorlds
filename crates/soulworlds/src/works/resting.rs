//! Loading a world for a visitor, and unloading one because nobody is in it.

use std::sync::atomic::Ordering;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::{World, raw};
use soulworlds_core::name::Key;
use soulworlds_core::view::{Why, WorldNumber};
use soulworlds_core::work::start::let_rest;
use soulworlds_core::work::{Busy, Check, Load, Operation, People, Turns, Unload, check};

use super::{Listener, Waiting, Works, lock};
use crate::rest::Link;
use crate::travel::handle;

/// Why a world is not worked on.
#[derive(Debug)]
pub enum Refused {
    /// Other work has it, whose end is told.
    Taken,
    /// For this reason.
    Because(Message),
}

impl Works {
    /// Says who looks after worlds that come and go by themselves. Only while the plugin loads.
    pub fn link(&self, link: Link) {
        // There is one.
        let _ = self.0.rest.set(link);
    }

    /// Loads a world for a visitor.
    pub fn wake(&self, key: &Key, name: &str) -> Result<(), Refused> {
        let load = Load::new(key.clone(), name, Check::Folder);
        self.begin_quietly(Box::new(load), Listener::Visitor)
    }

    /// Unloads a world because nobody is in it, unless somebody is on the way there by then.
    pub fn let_rest(&self, key: &Key, name: &str) -> Result<(), Refused> {
        let unload = Unload::new(key.clone(), name, People::Stay).because(Why::Empty);
        self.begin_quietly(Box::new(unload), Listener::Rest)
    }

    fn begin_quietly(&self, operation: Box<dyn Operation>, asker: Listener) -> Result<(), Refused> {
        check(&*operation, &self.0.worlds.view()).map_err(Refused::Because)?;
        let what = Waiting {
            operation,
            asker,
            resumed: None,
            order: None,
        };
        self.add(what, Turns::Asked).map_err(|busy| match busy {
            Busy::Taken => Refused::Taken,
            Busy::Full => Refused::Because(busy.message("")),
        })?;
        self.go_on(None);
        Ok(())
    }

    /// Whether a backup reads the worlds.
    pub fn is_backing_up(&self) -> bool {
        self.0.is_backing_up.load(Ordering::Relaxed)
    }

    /// Whether the server copies a loaded world for us, and unloads none without a save meanwhile.
    pub fn is_copying(&self) -> bool {
        lock(&self.0.copy)
            .as_ref()
            .is_some_and(|(_, end)| end.is_none())
    }

    /// Whether a loaded world is not ours to unload: only who has opened it knows how to do that
    /// again, or the server needs it.
    pub fn is_foreign(&self, key: &Key, number: WorldNumber) -> bool {
        let world = World(handle(number));
        let is_known = || {
            let view = self.0.worlds.view();
            view.get(key)
                .is_some_and(|world| !world.entry.generator.is_empty())
        };
        lock(&self.0.foreign).contains(key)
            || raw::server::respawn_world().is_ok_and(|own| World(own) == world)
            // A plugin fills it, and the table does not say which one.
            || raw::trim::generator(world.0).is_ok_and(|id| !id.is_empty()) && !is_known()
    }

    /// Notes whether a world that has just opened is there because of work of ours. When the plugin
    /// starts, one it knows may be there from before.
    pub(super) fn note_opener(&self, key: &Key, is_known: bool) {
        let is_ours = is_known || lock(&self.0.queue).has(key);
        let mut foreign = lock(&self.0.foreign);
        foreign.retain(|other| other != key);
        if !is_ours {
            foreign.push(key.clone());
        }
    }

    /// Lets the worlds rest that are too many for the start.
    pub(super) fn leave_unloaded(&self) {
        let most = self.0.worlds.view().settings.world.most_loaded;
        if most == 0 {
            return;
        }
        let resting = self.0.worlds.change(let_rest);
        if resting > 0 {
            let line = Message::new("work.rest.start").arg(resting).arg(most);
            self.0.worlds.tell(Sender::Console, line);
        }
    }

    /// Tells that work on these worlds is over, or why nothing came of it.
    pub(super) fn has_ended(&self, keys: &[Key], refused: Option<&Message>) {
        if let Some(rest) = self.0.rest.get() {
            for key in keys {
                rest.ended(key, refused);
            }
        }
    }
}
