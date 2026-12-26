//! Whose set players wear in a world.

use super::{DEFAULT, Group, Groups, Share, Shares};
use crate::name::Key;
use crate::named::Named as _;
use crate::settings::Inventories;
use crate::world::Identity;

/// What a set belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    /// A world, for what it has for itself.
    World(Identity),
    /// The number of a group.
    Group(u64),
}

/// The game mode a set is for, by the number of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Mode(pub u8);

impl Mode {
    /// Survival, adventure, creative, spectator: whose set is taken first if game modes have none of
    /// their own any more.
    pub(crate) const BY_WORTH: [Self; 4] = [Self(0), Self(2), Self(1), Self(3)];
}

/// Which set is meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Whose {
    /// Of what.
    pub owner: Owner,
    /// For which game mode; `None` if it was packed while they had no sets of their own.
    pub mode: Option<Mode>,
}

/// Whose shares belong into a world. What is not named here stays as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wants {
    parts: Vec<(Owner, Shares)>,
}

impl Wants {
    /// Each owner with its shares. None is there twice.
    pub fn parts(&self) -> &[(Owner, Shares)] {
        &self.parts
    }

    /// The owner of a share; `None` if it stays as it is.
    pub fn owner(&self, share: Share) -> Option<Owner> {
        let own = self.parts.iter().find(|(_, shares)| shares.has(share));
        own.map(|(owner, _)| *owner)
    }

    /// The same without what these do not want to be touched.
    #[must_use]
    pub fn without(&self, is_left: impl Fn(Owner) -> bool) -> Self {
        let parts = self.parts.iter().filter(|(owner, _)| !is_left(*owner));
        Self {
            parts: parts.copied().collect(),
        }
    }
}

/// Finds out what belongs into a world. `identity` is that of the world; without one nobody could say
/// later whose the set was, so nothing is touched. `claimed` is the name of the group another plugin
/// wants for it: that one counts alone, if it is there.
pub fn wants(
    groups: &Groups,
    set: &Inventories,
    (name, key, identity): (&str, &Key, Option<Identity>),
    claimed: Option<&str>,
) -> Wants {
    let Some(identity) = identity.filter(|_| !is_unsure(groups)) else {
        return Wants::default();
    };
    let optional = set.share_handling.active();
    let mut own: Vec<&Group> = claimed
        .and_then(|name| groups.find(name))
        .into_iter()
        .collect();
    if own.is_empty() {
        let all = groups.all().iter().map(|one| &**one);
        own.extend(all.filter(|one| one.has(name, key)));
    }
    if own.is_empty() && set.share_handling.default_ungrouped_worlds {
        own.extend(groups.find(DEFAULT));
    }
    let disabled = own.iter().fold(Shares::NONE, |all, one| all | one.disabled);
    let mut left = (Shares::usual() | optional) - disabled;
    let mut parts = Vec::with_capacity(own.len() + 1);
    // By name: if two share the same, the first one has it.
    for group in own {
        let shares = group.shares & left;
        if !shares.is_empty() {
            parts.push((Owner::Group(group.number), shares));
            left = left - shares;
        }
    }
    if !set.share_handling.use_optionals_for_ungrouped_worlds {
        left = left - optional;
    }
    if !left.is_empty() {
        parts.push((Owner::World(identity), left));
    }
    Wants { parts }
}

/// Whether nobody knows which groups there are.
fn is_unsure(groups: &Groups) -> bool {
    groups.is_closed && groups.all().is_empty()
}

/// Two groups that share the same in the same world.
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    /// The one that has it.
    pub first: Box<str>,
    /// The one that does not.
    pub second: Box<str>,
    /// The world, by its name.
    pub world: Box<str>,
    /// What both share.
    pub shares: Shares,
}

/// Finds all of them in these worlds, given by name and key.
pub fn conflicts<'a>(
    groups: &Groups,
    worlds: impl IntoIterator<Item = (&'a str, &'a Key)>,
) -> Vec<Conflict> {
    let mut found = Vec::new();
    for (name, key) in worlds {
        let own = groups.all().iter().filter(|one| one.has(name, key));
        let own: Vec<_> = own.collect();
        for (at, second) in own.iter().enumerate() {
            for first in &own[..at] {
                let shares = first.shares & second.shares;
                if !shares.is_empty() {
                    found.push(Conflict {
                        first: first.name().into(),
                        second: second.name().into(),
                        world: name.into(),
                        shares,
                    });
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::Worlds;
    use super::*;
    use crate::settings::Settings;

    fn group(name: &str, worlds: &str, shares: &str, disabled: &str) -> Group {
        let read = |text: &str| Shares::read(text.split(',').filter(|one| !one.is_empty()));
        Group {
            worlds: worlds
                .split(',')
                .map(|one| Worlds::read(one).unwrap())
                .collect(),
            shares: read(shares).unwrap(),
            disabled: read(disabled).unwrap(),
            ..Group::new(name)
        }
    }

    fn asked(groups: &Groups, set: &Inventories, name: &str) -> Vec<(Owner, Vec<String>)> {
        let found = wants(
            groups,
            set,
            (name, &Key::parse(name).unwrap(), Some(Identity(7))),
            None,
        );
        found
            .parts()
            .iter()
            .map(|(owner, shares)| (*owner, shares.names()))
            .collect()
    }

    #[test]
    fn a_world_can_be_in_several_groups_with_different_shares() {
        // The example of the original's documentation.
        let groups = Groups::new([
            group("group1", "world1,world2", "last_location", ""),
            group("group2", "world3,world4", "last_location", ""),
            group("group3", "world*", "all,-last_location", ""),
        ]);
        let mut set = Settings::default().inventories;
        let of = |name: &str| Owner::Group(Group::new(name).number);
        let last = vec!["last_location".to_owned()];
        let rest = vec!["all".to_owned(), "-last_location".to_owned()];
        assert_eq!(
            asked(&groups, &set, "world1"),
            [(of("group3"), rest.clone())]
        );
        // Whoever looks after a world says which group counts.
        let key = Key::parse("world1").unwrap();
        let world = ("world1", &key, Some(Identity(7)));
        let claimed = wants(&groups, &set, world, Some("GROUP2"));
        assert_eq!(claimed.owner(Share::Xp), Some(Owner::World(Identity(7))));
        assert_eq!(
            wants(&groups, &set, world, Some("none")).owner(Share::Xp),
            Some(of("group3"))
        );
        set.share_handling.active_optional_shares = vec![Share::LastLocation];
        let both = |name| [(of(name), last.clone()), (of("group3"), rest.clone())];
        assert_eq!(asked(&groups, &set, "world1"), both("group1"));
        assert_eq!(asked(&groups, &set, "world4"), both("group2"));
        assert_eq!(
            asked(&groups, &set, "other")[0].0,
            Owner::World(Identity(7))
        );
        let worlds = ["world1", "world4"].map(|name| (name, Key::parse(name).unwrap()));
        let worlds = || worlds.iter().map(|(name, key)| (*name, key));
        assert_eq!(conflicts(&groups, worlds()), []);

        let mut more = groups.clone();
        more.set(group("a", "world1", "inventory,xp", ""));
        let found = conflicts(&more, worlds());
        assert_eq!(
            (found.len(), &*found[0].first, &*found[0].second),
            (1, "a", "group3")
        );
        let has = wants(
            &more,
            &set,
            ("world1", &Key::parse("world1").unwrap(), Some(Identity(7))),
            None,
        );
        assert_eq!(has.owner(Share::Xp), Some(of("a")));
        assert_eq!(has.owner(Share::Lvl), Some(of("group3")));
    }

    #[test]
    fn what_no_group_shares_belongs_to_the_world_unless_it_is_disabled() {
        let groups = Groups::new([
            group(DEFAULT, "overworld", "all", ""),
            group("lobby", "lobby", "inventory", "last_location,health"),
        ]);
        let mut set = Settings::default().inventories;
        let has = |groups: &Groups, set: &Inventories, name: &str, share| {
            let identity = Some(Identity(7));
            let world = (name, &Key::parse(name).unwrap(), identity);
            wants(groups, set, world, None).owner(share)
        };
        let world = Some(Owner::World(Identity(7)));
        let main = Some(Owner::Group(Group::new(DEFAULT).number));
        assert_eq!(has(&groups, &set, "lobby", Share::Xp), world);
        assert_eq!(has(&groups, &set, "lobby", Share::HitPoints), None);
        set.share_handling.active_optional_shares = vec![Share::LastLocation];
        assert_eq!(has(&groups, &set, "lobby", Share::LastLocation), None);
        assert_eq!(has(&groups, &set, "other", Share::LastLocation), world);
        set.share_handling.use_optionals_for_ungrouped_worlds = false;
        assert_eq!(has(&groups, &set, "other", Share::LastLocation), None);
        assert_eq!(has(&groups, &set, "overworld", Share::LastLocation), main);
        set.share_handling.default_ungrouped_worlds = true;
        assert_eq!(has(&groups, &set, "other", Share::Xp), main);
        assert_eq!(has(&groups, &set, "lobby", Share::Xp), world);

        let mut closed = groups.clone();
        closed.is_closed = true;
        assert_eq!(
            has(&closed, &set, "overworld", Share::Xp),
            main,
            "earlier ones hold"
        );
        let mut unsure = Groups::default();
        unsure.is_closed = true;
        assert_eq!(has(&unsure, &set, "overworld", Share::Xp), None);
        let nobody = Key::parse("odd").unwrap();
        let odd = wants(&groups, &set, ("odd", &nobody, None), None);
        assert_eq!(odd, Wants::default());
    }
}
