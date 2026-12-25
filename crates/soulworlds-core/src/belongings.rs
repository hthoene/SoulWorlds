//! What belongs to a world and does not stand in its entry: where its portals lead, the portals in it,
//! and its place in the groups that name it. It leaves with a world that is deleted and comes back with it. What only names a world, such
//! as a link that leads there, stays.
//!
//! Something else that belongs to a world is a field here.

use std::sync::Arc;

use soulkit::message::Message;

use crate::fields::{Fields, NotRead};
use crate::link::{self, Link, Links};
use crate::portal::{Portal, Portals};
use crate::store::{names_from_text, names_to_text};
use crate::view::View;
use crate::world::Entry;

/// All of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Belongings {
    /// Where its Nether and End portals lead because an operator has said so.
    pub link: Option<Arc<Link>>,
    /// The portals in it.
    pub portals: Vec<Arc<Portal>>,
    /// The numbers of the groups that name it, not those with a pattern it fits.
    pub groups: Vec<u64>,
}

impl Belongings {
    /// What belongs to this world now.
    pub(crate) fn of(view: &View, world: &Entry) -> Self {
        let is_own = |link: &&Arc<Link>| *link.from() == world.key && !link.is_lost(world);
        let own = |portal: &&Arc<Portal>| portal.world == world.key && !portal.is_lost(world);
        Self {
            link: view.links.all().iter().find(is_own).cloned(),
            portals: view.portals().all().iter().filter(own).cloned().collect(),
            groups: view.groups().naming(&world.name, &world.key).collect(),
        }
    }

    /// Refuses to give something back that no file takes at the moment.
    pub(crate) fn check(&self, view: &View) -> Result<(), Message> {
        let is_closed = self.link.is_some() && view.links.is_closed
            || !self.portals.is_empty() && view.portals().is_closed
            || !self.groups.is_empty() && view.groups().is_closed;
        if is_closed {
            Err(Message::new("work.restore.closed"))
        } else {
            Ok(())
        }
    }

    /// Takes it out of the tables. What stands in a file that cannot be read stays there, and belongs to
    /// no other world.
    pub(crate) fn leave(&self, view: &mut View, world: &Entry) {
        if let Some(link) = self.link.as_ref().filter(|_| !view.links.is_closed) {
            view.links.take(link.from().short());
        }
        if !self.portals.is_empty() && !view.portals().is_closed {
            view.change_portals(|all| {
                for portal in &self.portals {
                    all.take(&portal.name);
                }
            });
        }
        if !self.groups.is_empty() && !view.groups().is_closed {
            view.change_groups(|all| all.leave(&world.name, &world.key));
        }
    }

    /// Gives it to the world that is back, perhaps with another name or identity. Doing it twice
    /// changes nothing.
    pub(crate) fn come_back(&self, view: &mut View, world: &Entry) {
        if let Some(old) = self.link.as_ref().filter(|_| !view.links.is_closed) {
            let mut link = Link::new(world.key.clone(), world.identity);
            for (portal, _) in link::Portal::ALL {
                link.set(portal, old.to(portal));
            }
            view.links.set(link);
        }
        if !self.groups.is_empty() && !view.groups().is_closed {
            view.change_groups(|all| all.join(&self.groups, &world.name, &world.key));
        }
        if self.portals.is_empty() || view.portals().is_closed {
            return;
        }
        view.change_portals(|all| {
            for old in &self.portals {
                let mut portal = Portal::clone(old);
                portal.world.clone_from(&world.key);
                portal.identity = world.identity;
                let name = portal.name.clone();
                let is_other = |all: &Portals, name: &str| {
                    let there = all.find(name);
                    there.is_some_and(|one| one.world != world.key || one.area != portal.area)
                };
                // Somebody may have given its name to another one meanwhile.
                let mut number = 2;
                while is_other(all, &portal.name) {
                    portal.name = format!("{name}-{number}").into();
                    number += 1;
                }
                all.set(portal);
            }
        });
    }

    pub(crate) fn write(&self, into: &mut Fields) {
        if let Some(link) = &self.link {
            into.put("link", &names_to_text(std::slice::from_ref(link)));
        }
        if !self.portals.is_empty() {
            into.put("portals", &names_to_text(&self.portals));
        }
        if !self.groups.is_empty() {
            let numbers = self.groups.iter().map(|number| format!("{number:016x}"));
            into.put("groups", &numbers.collect::<Vec<_>>().join(" "));
        }
    }

    pub(crate) fn read(fields: &Fields) -> Result<Self, NotRead> {
        let read = |name| fields.text(name).unwrap_or_default();
        let links: Links = names_from_text(read("link")).ok_or(NotRead::Missing("link"))?;
        let portals: Portals =
            names_from_text(read("portals")).ok_or(NotRead::Missing("portals"))?;
        let groups = read("groups").split_whitespace();
        let groups = groups.map(|number| u64::from_str_radix(number, 16));
        let groups: Result<_, _> = groups.collect();
        Ok(Self {
            groups: groups.map_err(|_| NotRead::Missing("groups"))?,
            link: links.all().first().cloned(),
            portals: portals.all().to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use soulkit::pos::{BlockBox, BlockPos};

    use super::*;
    use crate::group::{Group, Groups, Worlds};
    use crate::name::Key;
    use crate::world::{Environment, Identity};

    fn world(name: &str, identity: u128) -> Entry {
        let mut entry = Entry::new(name, Key::parse(name).unwrap(), Environment::Normal);
        entry.identity = Some(Identity(identity));
        entry
    }

    #[test]
    fn it_leaves_and_comes_back_beside_what_has_come_meanwhile() {
        let mut view = View::default();
        let (arena, other) = (world("arena", 1), world("other", 2));
        view.put_all([arena.clone(), other.clone()]);
        let area = |x| BlockBox::new(BlockPos::new(x, 64, 0), BlockPos::new(x + 1, 66, 0));
        let mut link = Link::new(arena.key.clone(), arena.identity);
        link.set(link::Portal::End, Some("Deep"));
        view.links.set(link);
        for (name, world, x) in [("exit", &arena, 0), ("gate", &arena, 5), ("hub", &other, 0)] {
            let portal = Portal::new(name, world.key.clone(), area(x), &view);
            view.change_portals(|all| all.set(portal));
        }
        let named = |names: &[&str]| -> Vec<_> {
            let read = names.iter().map(|name| Worlds::read(name).unwrap());
            read.collect()
        };
        let mut games = Group::new("games");
        games.worlds = named(&["Arena", "other"]);
        let mut all = Group::new("all");
        all.worlds = named(&["*"]);
        view.change_groups(|groups| *groups = Groups::new([games, all]));
        let before = view.clone();
        let own = Belongings::of(&view, &arena);
        assert_eq!((own.link.is_some(), own.portals.len()), (true, 2));
        assert_eq!(own.groups, [Group::new("games").number]);
        let mut fields = Fields::default();
        own.write(&mut fields);
        let read = Fields::read(&fields.to_string()).unwrap();
        assert_eq!(Belongings::read(&read), Ok(own.clone()));
        assert_eq!(
            Belongings::read(&Fields::default()),
            Ok(Belongings::default())
        );

        own.leave(&mut view, &arena);
        assert_eq!((view.links.all().len(), view.portals().all().len()), (0, 1));
        let worlds_of = |view: &View, name| view.groups().find(name).unwrap().worlds.clone();
        assert_eq!(worlds_of(&view, "games"), named(&["other"]));
        assert_eq!(worlds_of(&view, "all"), named(&["*"]));
        let mut same = view.clone();
        own.come_back(&mut same, &arena);
        own.come_back(&mut same, &arena);
        assert_eq!(same.links.all(), before.links.all());
        assert_eq!(same.portals().all(), before.portals().all());
        assert_eq!(worlds_of(&same, "games"), named(&["other", "arena"]));

        let taken = Portal::new("Exit", other.key.clone(), area(9), &view);
        view.change_portals(|all| all.set(taken));
        let back = world("back", 3);
        own.come_back(&mut view, &back);
        own.come_back(&mut view, &back);
        let names = view
            .portals()
            .all()
            .iter()
            .map(|one| (&*one.name, one.world.short()));
        let expected = [
            ("Exit", "other"),
            ("exit-2", "back"),
            ("gate", "back"),
            ("hub", "other"),
        ];
        assert_eq!(names.collect::<Vec<_>>(), expected);
        assert_eq!(
            view.links.find("back").unwrap().to(link::Portal::End),
            Some("Deep")
        );

        assert_eq!(worlds_of(&view, "games"), named(&["other", "back"]));
        view.links.is_closed = true;
        assert!(own.check(&view).is_err() && Belongings::default().check(&view).is_ok());
    }
}
