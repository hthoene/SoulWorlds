//! A copy of the worlds that several lines change. It counts if all of them agree.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulworlds_core::group::Groups;
use soulworlds_core::name::Key;
use soulworlds_core::named::{All, Named};
use soulworlds_core::portal::{Portal, Portals};
use soulworlds_core::store;
use soulworlds_core::view::View;
use soulworlds_core::world::Entry;

use crate::Seen;

/// A copy of the worlds, for one change that is made of several lines.
#[derive(Debug)]
pub struct Trial {
    before: Arc<View>,
    now: Mutex<Now>,
}

#[derive(Debug)]
struct Now {
    view: Arc<View>,
    /// Portals that are gone, whose blocks go with them.
    cleared: Vec<Portal>,
}

/// What has become of a trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Committed {
    /// It counts now.
    Done,
    /// Somebody else has changed the same at the same moment, so nothing was changed. Try it again
    /// with the worlds as they are now.
    TooLate,
}

fn is_same<T: Named>(one: &All<T>, other: &All<T>) -> bool {
    let (one, other) = (one.all(), other.all());
    one.len() == other.len() && one.iter().zip(other).all(|(a, b)| Arc::ptr_eq(a, b))
}

impl Trial {
    /// These worlds, with nothing changed yet.
    pub fn new(view: Arc<View>) -> Self {
        let now = Now {
            view: Arc::clone(&view),
            cleared: Vec::new(),
        };
        Self {
            before: view,
            now: Mutex::new(now),
        }
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The worlds as they are after the lines until now.
    pub fn view(&self) -> Arc<View> {
        Arc::clone(&self.now().view)
    }

    pub(crate) fn change<R>(&self, edit: impl FnOnce(&mut View) -> R) -> R {
        edit(Arc::make_mut(&mut self.now().view))
    }

    pub(crate) fn clear(&self, portal: &Portal) {
        self.now().cleared.push(portal.clone());
    }

    /// Makes it count: the worlds that differ, portals and groups. `seen` is what lines without a trial
    /// change. With other groups it touches files, so only beside the tick then.
    pub fn commit(&self, seen: &Seen, by: Sender) -> Result<Committed, Message> {
        let new = self.view();
        if !is_same(self.before.groups(), new.groups()) {
            return self.commit_groups(seen, by, new.groups());
        }
        let worlds: Vec<_> = self.worlds(&new).collect();
        let portals = Some(new.portals()).filter(|all| !is_same(all, self.before.portals()));
        if worlds.is_empty() && portals.is_none() {
            return Ok(Committed::Done);
        }
        let mut done = Ok(Committed::TooLate);
        seen.server.change(by, &mut |view| {
            done = self.put(view, &worlds, portals);
        });
        if done == Ok(Committed::Done) {
            for portal in &self.now().cleared {
                seen.portals.clear(portal);
            }
        }
        done
    }

    /// The worlds with other values: as they were and as they shall be.
    fn worlds<'v>(
        &'v self,
        new: &'v View,
    ) -> impl Iterator<Item = (&'v Arc<Entry>, &'v Arc<Entry>)> {
        let all = self.before.worlds().iter();
        let all = all.filter_map(|old| Some((&old.entry, &new.get(&old.entry.key)?.entry)));
        all.filter(|(old, new)| !Arc::ptr_eq(old, new))
    }

    fn put(
        &self,
        view: &mut View,
        worlds: &[(&Arc<Entry>, &Arc<Entry>)],
        portals: Option<&Portals>,
    ) -> Result<Committed, Message> {
        if view.is_closed && !worlds.is_empty() {
            return Err(store::closed().message());
        }
        if view.portals().is_closed && portals.is_some() {
            return Err(Message::new("portal.closed"));
        }
        let is_as = |key: &Key, old: &Arc<Entry>| {
            let world = view.get(key);
            world.is_some_and(|world| Arc::ptr_eq(&world.entry, old))
        };
        let is_late = !worlds.iter().all(|(old, _)| is_as(&old.key, old))
            || (portals.is_some() && !is_same(view.portals(), self.before.portals()));
        if is_late {
            return Ok(Committed::TooLate);
        }
        for (old, new) in worlds {
            view.edit(&old.key, |entry| *entry = Entry::clone(new));
        }
        if let Some(portals) = portals {
            view.change_portals(|all| *all = portals.clone());
        }
        Ok(Committed::Done)
    }

    fn commit_groups(&self, seen: &Seen, by: Sender, new: &Groups) -> Result<Committed, Message> {
        let changed = seen.inventories.change_groups(by, &|view| {
            if view.groups().is_closed {
                return Err(Message::new("inventory.closed"));
            }
            if !is_same(view.groups(), self.before.groups()) {
                return Err(Message::new(TOO_LATE));
            }
            view.change_groups(|all| *all = new.clone());
            Ok(())
        });
        match changed {
            Ok(_) => Ok(Committed::Done),
            Err(why) if why == Message::new(TOO_LATE) => Ok(Committed::TooLate),
            Err(why) => Err(why),
        }
    }
}

const TOO_LATE: &str = "admin.through.too-late";
