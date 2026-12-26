//! What becomes of the sets of players when a group loses worlds or shares: each world begins with a copy
//! of what they had in the group.

use super::{Owner, Shares};
use crate::view::View;

/// Worlds that begin with a copy, each with the shares.
pub type Copies = Vec<(Owner, Shares)>;

/// For each group the worlds that have for themselves afterwards what was the group's before.
pub fn left(before: &View, after: &View) -> Vec<(Owner, Copies)> {
    let mut all: Vec<(Owner, Copies)> = Vec::new();
    for world in after.worlds() {
        let entry = &world.entry;
        let was = before.wants_of(&entry.name, &entry.key, entry.identity);
        let will = after.wants_of(&entry.name, &entry.key, entry.identity);
        for (group, had) in was.parts() {
            let Owner::Group(_) = group else {
                continue;
            };
            for (own, has) in will.parts() {
                let shares = *had & *has;
                if !matches!(own, Owner::World(_)) || shares.is_empty() {
                    continue;
                }
                match all.iter_mut().find(|(one, _)| one == group) {
                    Some((_, to)) => to.push((*own, shares)),
                    None => all.push((*group, vec![(*own, shares)])),
                }
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::group::{Group, Share, Worlds};
    use crate::name::Key;
    use crate::settings::Settings;
    use crate::world::{Entry, Environment, Identity};

    #[test]
    fn a_world_that_leaves_begins_with_a_copy() {
        let mut view = View::new(Settings::default().into(), Vec::new());
        view.has_inventories = true;
        for (name, number) in [("a", 1), ("b", 2)] {
            let mut entry = Entry::new(name, Key::parse(name).unwrap(), Environment::Normal);
            entry.identity = Some(Identity(number));
            view.put(entry);
        }
        let mut group = Group::new("both");
        group.worlds = ["a", "b"].map(|name| Worlds::read(name).unwrap()).into();
        group.shares = Shares::of(&[Share::Xp, Share::Lvl]);
        let own = Owner::Group(group.number);
        view.change_groups(|all| all.set(group.clone()));
        let before = view.clone();
        group.worlds.pop();
        view.change_groups(|all| all.set(group.clone()));
        let b = Owner::World(Identity(2));
        assert_eq!(left(&before, &view), [(own, vec![(b, group.shares)])]);
        assert_eq!(left(&view, &before), []);
        let mut last = view.clone();
        group.shares = Shares::of(&[Share::Xp]);
        last.change_groups(|all| all.set(group));
        let a = Owner::World(Identity(1));
        assert_eq!(
            left(&view, &last),
            [(own, vec![(a, Shares::of(&[Share::Lvl]))])]
        );
    }
}
