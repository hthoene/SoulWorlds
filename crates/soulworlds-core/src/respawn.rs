//! Where somebody comes back who has died, or who leaves an End through its portal.

use soulkit::message::Message;

use crate::carried::{Now, Record};
use crate::link::{self, Portal};
use crate::name::Key;
use crate::view::{View, World};
use crate::world::Environment;

/// What the server has found.
#[derive(Clone, Debug)]
pub struct Found {
    /// The world it would take them to.
    pub world: Key,
    /// Whether that is because of a bed.
    pub is_bed: bool,
    /// Whether it is because of a respawn anchor.
    pub is_anchor: bool,
    /// Whether they leave an End through its portal instead of having died.
    pub is_leaving: bool,
}

/// Where they come back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Where the server has found.
    Server,
    /// Around the spawn of this world, or right there.
    Spawn(Key),
}

/// The world somebody comes back in who has died in this one, or leaves it through the portal of an
/// End; `None` if the server decides. `can_be` says of a world whether it can be that one: it is
/// open, or will be by then.
pub fn world_after<'a>(
    view: &'a View,
    from: &World,
    is_leaving: bool,
    can_be: impl Fn(&World) -> bool,
) -> Result<Option<&'a World>, Message> {
    let set = &view.settings.spawn;
    let named = &*from.entry.properties.respawn.respawn_world;
    if !named.is_empty() {
        let world = view.find_named(named).filter(|world| can_be(world));
        return world.map(Some).ok_or_else(|| {
            Message::new("players.no-respawn-world")
                .arg(Message::text(named))
                .arg(Message::text(&*from.entry.name))
        });
    }
    let above = match from.entry.environment {
        Environment::Normal => None,
        Environment::Nether => link::by_name(view, &from.entry, Portal::Nether),
        Environment::End => link::by_name(view, &from.entry, Portal::End),
    };
    // The Nether of a Nether is none it belongs to.
    let above = above.filter(|world| world.entry.environment == Environment::Normal);
    let above = above.filter(|world| set.default_respawn_in_overworld && can_be(world));
    // Nobody would get out of an End otherwise.
    let is_same = set.default_respawn_within_same_world && !is_leaving;
    let same = || is_same.then(|| view.get(&from.entry.key));
    Ok(above.or_else(|| same().flatten().filter(|world| can_be(world))))
}

/// Whether the server's place is a respawn point of theirs that counts for somebody who has died
/// here. `is_point` says that it is one which a command has set.
fn counts(from: &World, found: &Found, is_point: bool) -> bool {
    let rules = &from.entry.properties.respawn;
    // The game takes a point of a command for a bed, and so does everybody else.
    (found.is_bed || is_point) && rules.bed_respawn || found.is_anchor && rules.anchor_respawn
}

/// Decides where somebody comes back who has died in a world. `record` says whose world their
/// respawn point is in. With the answer comes what an operator has to know.
pub fn decide(
    now: &Now<'_>,
    from: &Key,
    found: &Found,
    record: Option<&Record>,
) -> (Answer, Option<Message>) {
    let view = now.view;
    let Some(from) = view.get(from) else {
        return (Answer::Server, None);
    };
    let bed = record.and_then(Record::bed);
    let bed = bed.filter(|bed| bed.world.key == found.world);
    let is_point = bed.as_ref().is_some_and(|bed| bed.is_forced);
    let has_point = found.is_bed || found.is_anchor || is_point;
    // The world of this name may be another one since a moment ago.
    let is_theirs = bed.is_none_or(|bed| {
        let own = bed.world.identity;
        own.is_none() || own == now.identity(&found.world)
    });
    if is_theirs && counts(from, found, is_point) {
        return (Answer::Server, None);
    }
    let set = &view.settings.spawn;
    let (to, wrong) = match world_after(view, from, found.is_leaving, World::is_open) {
        Ok(to) => (to, None),
        Err(why) => (None, Some(why)),
    };
    let Some(to) = to else {
        // The server has found nothing but the point that does not count.
        let main = has_point.then(|| Answer::Spawn(Key::main()));
        return (main.unwrap_or(Answer::Server), wrong);
    };
    let to = &to.entry.key;
    let is_there = found.world == *to;
    let keeps_point = !set.enforce_respawn_at_world_spawn && has_point && is_theirs;
    let is_same = to.is_main() && !has_point && set.apply_respawn_radius;
    if is_there && (keeps_point || is_same) {
        return (Answer::Server, None);
    }
    (Answer::Spawn(to.clone()), None)
}

/// A column around the spawn, by a number nobody has chosen: as far to each side as the radius says.
pub fn spread([x, z]: [i32; 2], radius: u32, drawn: u64) -> [i32; 2] {
    let wide = u64::from(radius) * 2 + 1;
    let to = |at: i32, drawn: u64| {
        let away = i64::try_from(drawn % wide).unwrap_or(0) - i64::from(radius);
        i32::try_from(i64::from(at) + away).unwrap_or(at)
    };
    [to(x, drawn >> 32), to(z, drawn & u64::from(u32::MAX))]
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::carried::{Bed, Then};
    use crate::settings::{Joining, Settings};
    use crate::view::{Status, WorldNumber};
    use crate::world::{Entry, Identity};

    fn key(name: &str) -> Key {
        Key::parse(name).unwrap()
    }

    /// All open, their identity is their place in the row.
    fn worlds(change: impl Fn(&mut Joining)) -> View {
        let all = [
            ("overworld", Environment::Normal),
            ("arena", Environment::Normal),
            ("arena_nether", Environment::Nether),
            ("lone_the_end", Environment::End),
            ("hub", Environment::Normal),
        ];
        let mut settings = Settings::default();
        change(&mut settings.spawn);
        let entries = (1..).zip(all).map(|(number, (name, environment))| {
            let mut entry = Entry::new(name, key(name), environment);
            entry.identity = Some(Identity(number));
            entry
        });
        let mut view = View::new(Arc::new(settings), entries.collect());
        for (index, (name, _)) in (0..).zip(all) {
            let generation = 0;
            view.set_status(&key(name), Status::Open(WorldNumber { index, generation }));
        }
        view
    }

    fn told(view: &View, from: &str, found: (&str, &str), record: Option<&Record>) -> String {
        let now = Now {
            view,
            others: &|_| None,
        };
        let found = Found {
            world: key(found.0),
            is_bed: found.1 == "bed",
            is_anchor: found.1 == "anchor",
            is_leaving: found.1 == "portal",
        };
        match decide(&now, &key(from), &found, record) {
            (Answer::Server, None) => "server".into(),
            (Answer::Server, Some(_)) => "server, and a warning".into(),
            (Answer::Spawn(world), _) => world.short().into(),
        }
    }

    const NONE: (&str, &str) = ("overworld", "");

    #[test]
    fn the_rules_come_one_after_another() {
        let mut view = worlds(|_| {});
        assert_eq!(told(&view, "overworld", NONE, None), "server");
        assert_eq!(told(&view, "arena", NONE, None), "arena");
        assert_eq!(told(&view, "arena_nether", NONE, None), "arena");
        // There is no world lone.
        assert_eq!(told(&view, "lone_the_end", NONE, None), "lone_the_end");
        let leaving = ("overworld", "portal");
        assert_eq!(told(&view, "lone_the_end", leaving, None), "server");
        assert_eq!(told(&view, "elsewhere", NONE, None), "server");
        view.edit(&key("arena"), |world| {
            world.properties.respawn.respawn_world = "hub".into();
        });
        assert_eq!(told(&view, "arena", NONE, None), "hub");
        view.set_status(&key("hub"), Status::Opening);
        assert_eq!(told(&view, "arena", NONE, None), "server, and a warning");

        view.edit(&key("arena"), |world| {
            world.properties.respawn.bed_respawn = false;
        });
        assert_eq!(told(&view, "arena", ("hub", "bed"), None), "overworld");

        let view = worlds(|set| set.default_respawn_in_overworld = false);
        assert_eq!(told(&view, "arena_nether", NONE, None), "arena_nether");
        let view = worlds(|set| {
            set.default_respawn_in_overworld = false;
            set.default_respawn_within_same_world = false;
        });
        assert_eq!(told(&view, "arena_nether", NONE, None), "server");
        assert_eq!(told(&view, "arena", NONE, None), "server");
        let view = worlds(|set| set.apply_respawn_radius = false);
        assert_eq!(told(&view, "overworld", NONE, None), "overworld");
    }

    #[test]
    fn beds_and_anchors_come_first_unless_the_world_says_no() {
        let mut view = worlds(|_| {});
        assert_eq!(told(&view, "arena", ("hub", "bed"), None), "server");
        assert_eq!(told(&view, "arena", ("hub", "anchor"), None), "server");
        view.edit(&key("arena"), |world| {
            world.properties.respawn.bed_respawn = false;
        });
        assert_eq!(told(&view, "arena", ("hub", "bed"), None), "arena");
        assert_eq!(told(&view, "arena", ("arena", "bed"), None), "arena");
        assert_eq!(told(&view, "arena", ("hub", "anchor"), None), "server");

        let mut view = worlds(|set| {
            set.enforce_respawn_at_world_spawn = false;
        });
        view.edit(&key("arena"), |world| {
            world.properties.respawn.bed_respawn = false;
        });
        assert_eq!(told(&view, "arena", ("arena", "bed"), None), "server");
        assert_eq!(told(&view, "arena", ("hub", "bed"), None), "arena");

        let mut view = worlds(|set| set.default_respawn_within_same_world = false);
        view.edit(&key("arena"), |world| {
            world.properties.respawn.bed_respawn = false;
        });
        assert_eq!(told(&view, "arena", ("hub", "bed"), None), "overworld");
    }

    #[test]
    fn points_of_commands_count_like_beds_and_none_in_another_world() {
        let view = worlds(|_| {});
        let mut record = Record::default();
        let mut bed = Bed {
            world: Then {
                identity: Some(Identity(5)),
                key: key("hub"),
            },
            at: [1, 2, 3],
            yaw: 0.0,
            pitch: 0.0,
            is_forced: true,
        };
        record.set_bed(Some(&bed));
        assert_eq!(told(&view, "arena", ("hub", ""), Some(&record)), "server");
        assert_eq!(told(&view, "arena", NONE, Some(&record)), "arena");
        bed.world.identity = Some(Identity(77));
        record.set_bed(Some(&bed));
        assert_eq!(told(&view, "arena", ("hub", ""), Some(&record)), "arena");
        assert_eq!(told(&view, "arena", ("hub", "bed"), Some(&record)), "arena");
    }

    #[test]
    fn nobody_comes_back_farther_away_than_the_radius() {
        for drawn in (0..5000).map(|number: u64| number.wrapping_mul(0x9E37_79B9_7F4A_7C15)) {
            let [x, z] = spread([100, -7], 10, drawn);
            assert!((90..=110).contains(&x) && (-17..=3).contains(&z));
            assert_eq!(spread([100, -7], 0, drawn), [100, -7]);
        }
        let _ = spread([i32::MAX, i32::MIN], u32::MAX, u64::MAX);
    }
}
