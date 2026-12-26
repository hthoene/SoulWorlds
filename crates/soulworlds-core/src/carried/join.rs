//! Where somebody appears who joins.

use super::{Now, Record, Then};
use crate::access::{self, May};
use crate::name::Key;
use crate::settings::Joining;

/// What has become of the world somebody has left the game in.
#[derive(Clone, Debug, PartialEq)]
pub enum Stand {
    /// They can appear where they were.
    There,
    /// It is about to be loaded, or would be for them.
    Opening(Key),
    /// It has this name now.
    Renamed(Key),
    /// It is not loaded, is gone, or they may not be there any more. What they have there is kept
    /// for this world.
    Away(Then),
}

/// Looks at the world the server has saved with somebody. `since` is when they were here last, in
/// seconds since 1970, for those who have no record.
pub fn stand(
    record: &Record,
    saved: &Key,
    since: Option<u64>,
    now: &Now<'_>,
    may: May<'_>,
) -> Stand {
    let own = record.at().filter(|at| at.key == *saved);
    let own = own.unwrap_or_else(|| {
        let made = now.view.get(saved).and_then(|world| world.entry.made);
        let is_newer =
            record.at().is_none() && made.zip(since).is_some_and(|(made, was)| made > was);
        if is_newer {
            return Then {
                identity: None,
                key: saved.clone(),
            };
        }
        now.then(saved.clone())
    });
    let Some(name) = now.name_of(&own) else {
        // One that has never been open has no identity yet.
        let is_unseen = now
            .view
            .get(saved)
            .is_some_and(|world| world.entry.identity.is_none());
        return if is_unseen && now.view.will_come(saved) {
            Stand::Opening(saved.clone())
        } else {
            Stand::Away(own)
        };
    };
    // From the main world there is nowhere else to go.
    if name != Key::main() && access::has_access(now.view, &name, may).is_err() {
        return Stand::Away(own);
    }
    let known = now.view.get(&name);
    if now.view.will_come(&name) {
        Stand::Opening(name)
    } else if known.is_some_and(|world| !world.is_open()) {
        Stand::Away(own)
    } else if name == *saved {
        Stand::There
    } else {
        Stand::Renamed(name)
    }
}

/// A destination of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Destination<'a> {
    /// The name of the setting.
    pub setting: &'static str,
    /// What stands there.
    pub text: &'a str,
}

/// The destinations somebody begins at instead of where the server puts them, the first one that
/// can be reached.
pub fn first_place<'a>(
    settings: &'a Joining,
    is_new: bool,
    is_away: bool,
    may: May<'_>,
) -> impl Iterator<Item = Destination<'a>> + use<'a> {
    let first = Destination {
        setting: "spawn.first-spawn-location",
        text: &settings.first_spawn_location,
    };
    let join = Destination {
        setting: "spawn.join-destination",
        text: &settings.join_destination,
    };
    let stays = || !is_new && !is_away && may(access::BYPASS_JOIN);
    let has_join = settings.enable_join_destination && !join.text.is_empty() && !stays();
    let has_first = is_new && settings.first_spawn_override && !first.text.is_empty();
    let first = has_first.then_some(first).into_iter();
    first.chain(has_join.then_some(join))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::tests::then;
    use super::*;
    use crate::settings::Settings;
    use crate::view::{Status, View, Why, WorldNumber};
    use crate::world::{Entry, Environment, Identity};

    fn key(name: &str) -> Key {
        Key::parse(name).unwrap()
    }

    /// Open worlds.
    fn worlds(all: &[(&str, u128)]) -> View {
        let entry = |(name, identity): (&str, u128)| {
            let mut entry = Entry::new(name, key(name), Environment::Normal);
            entry.identity = Some(Identity(identity)).filter(|identity| identity.0 != 0);
            entry
        };
        let entries = all.iter().copied().map(entry).collect();
        let mut view = View::new(Arc::default(), entries);
        for (index, (name, _)) in (0..).zip(all) {
            let generation = 0;
            view.set_status(&key(name), Status::Open(WorldNumber { index, generation }));
        }
        view
    }

    fn at(world: &Then) -> Record {
        let mut record = Record::default();
        record.set_at(world);
        record
    }

    fn told(record: &Record, view: &View, since: Option<u64>) -> Stand {
        let now = Now {
            view,
            others: &|other| (*other == key("sky:odd")).then_some(Identity(5)),
        };
        let saved = record.at().map_or_else(|| key("arena"), |at| at.key);
        stand(record, &saved, since, &now, &|node| {
            node == "soulworlds.access.free"
        })
    }

    #[test]
    fn a_world_is_known_by_its_identity() {
        let own = then("arena", 7);
        let record = at(&own);
        assert_eq!(told(&record, &worlds(&[("arena", 7)]), None), Stand::There);
        let other = worlds(&[("arena", 8)]);
        assert_eq!(told(&record, &other, None), Stand::Away(own.clone()));
        let back = worlds(&[("arena", 8), ("old", 7)]);
        assert_eq!(told(&record, &back, None), Stand::Renamed(key("old")));
        assert_eq!(told(&record, &worlds(&[]), None), Stand::Away(own));
        assert_eq!(
            told(&at(&then("sky:odd", 5)), &worlds(&[]), None),
            Stand::There
        );
        let other = then("sky:odd", 4);
        assert_eq!(told(&at(&other), &worlds(&[]), None), Stand::Away(other));
    }

    #[test]
    fn a_world_that_is_coming_is_waited_for() {
        let own = then("arena", 7);
        let mut view = worlds(&[("arena", 7)]);
        view.set_status(&key("arena"), Status::Opening);
        assert_eq!(told(&at(&own), &view, None), Stand::Opening(key("arena")));
        view.set_status(&key("arena"), Status::Unloaded(Why::NotYet));
        assert_eq!(told(&at(&own), &view, None), Stand::Opening(key("arena")));
        view.edit(&key("arena"), |world| {
            world.properties.loading.auto_load = false;
        });
        assert_eq!(told(&at(&own), &view, None), Stand::Away(own.clone()));
        view.edit(&key("arena"), |world| world.identity = None);
        view.set_status(&key("arena"), Status::Opening);
        assert_eq!(told(&at(&own), &view, None), Stand::Opening(key("arena")));
        view.set_status(&key("arena"), Status::Unloaded(Why::ByHand));
        assert_eq!(told(&at(&own), &view, None), Stand::Away(own));
    }

    #[test]
    fn who_may_not_be_there_any_more_does_not_appear_there() {
        let mut settings = Settings::default();
        settings.world.enforce_access = true;
        let mut view = worlds(&[("arena", 7), ("free", 8)]);
        view.settings = Arc::new(settings);
        let own = then("arena", 7);
        assert_eq!(told(&at(&own), &view, None), Stand::Away(own));
        assert_eq!(told(&at(&then("free", 8)), &view, None), Stand::There);
    }

    #[test]
    fn a_world_made_after_the_last_visit_is_another_one() {
        let nobody = Record::default();
        let mut view = worlds(&[("arena", 7)]);
        assert_eq!(told(&nobody, &view, Some(100)), Stand::There);
        view.edit(&key("arena"), |world| world.made = Some(200));
        assert_eq!(told(&nobody, &view, Some(300)), Stand::There);
        assert_eq!(
            told(&nobody, &view, Some(100)),
            Stand::Away(then("arena", 0))
        );
        assert_eq!(told(&at(&then("arena", 7)), &view, Some(100)), Stand::There);
    }

    #[test]
    fn the_settings_name_where_one_begins() {
        let mut set = Joining::default();
        let places = |set: &Joining, is_new, is_away, may| {
            let all = first_place(set, is_new, is_away, &|_| may);
            all.map(|one| one.text.to_owned()).collect::<Vec<_>>()
        };
        set.first_spawn_location = "a:first".into();
        set.join_destination = "hub".into();
        assert_eq!(places(&set, true, true, false), [""; 0]);
        set.first_spawn_override = true;
        set.enable_join_destination = true;
        assert_eq!(places(&set, true, false, true), ["a:first", "hub"]);
        assert_eq!(places(&set, false, false, false), ["hub"]);
        assert_eq!(places(&set, false, false, true), [""; 0]);
        assert_eq!(places(&set, false, true, true), ["hub"]);
        set.join_destination = String::new();
        assert_eq!(places(&set, false, true, true), [""; 0]);
    }
}
