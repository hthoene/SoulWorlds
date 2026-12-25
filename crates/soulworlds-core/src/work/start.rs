//! Worlds that are there without having been asked for: at the start, from the server's own settings
//! and from other plugins.

use soulkit::message::Message;

use super::import::Check;
use super::{Load, Operation as _, cannot_open};
use crate::name::{Key, fits};
use crate::settings::Settings;
use crate::view::{Status, View, Why, World, WorldNumber};
use crate::world::property::Visit;
use crate::world::{Entry, Environment, Identity};

/// A world the server has loaded.
#[derive(Clone, Debug)]
pub struct Arrival {
    /// Its key.
    pub key: Key,
    /// The server's number for it.
    pub number: WorldNumber,
    /// What servers call it, such as `world_nether`.
    pub usual_name: Box<str>,
    /// Its identity.
    pub identity: Option<Identity>,
    /// What kind of world it is.
    pub environment: Environment,
    /// Its seed.
    pub seed: i64,
}

/// Enters a world that is loaded now: it is open from here on. One nobody knows is taken in if the
/// settings say so. Answers what an operator has to know.
pub fn arrive(view: &mut View, world: &Arrival) -> Option<Message> {
    let Some(known) = view.get(&world.key).map(|known| known.entry.clone()) else {
        if let Some(entry) = newcomer(view, world) {
            view.put(entry);
            view.set_status(&world.key, Status::Open(world.number));
        }
        return None;
    };
    // The folder knows better than the file.
    let mut now = Entry::clone(&known);
    now.identity = world.identity.or(known.identity);
    now.environment = world.environment;
    now.seed = Some(world.seed);
    let is_other = known.identity.is_some() && now.identity != known.identity;
    if now != *known {
        view.put(now);
    }
    view.set_status(&world.key, Status::Open(world.number));
    is_other.then(|| Message::new("work.exchanged").arg(Message::text(&*known.name)))
}

/// What is known about a world from elsewhere, if it shall be known at all.
fn newcomer(view: &View, world: &Arrival) -> Option<Entry> {
    let is_main = world.key.is_main();
    let settings = &view.settings.world;
    let is_wanted = if is_main {
        settings.auto_import_default_worlds
    } else {
        settings.auto_import_3rd_party_worlds
    };
    let name = match world.key.namespace() {
        _ if is_main => world.usual_name.clone(),
        "minecraft" => world.key.path().into(),
        space => format!("{space}_{}", world.key.path()).into(),
    };
    if !is_main && view.claims.of(&name, &world.key).is_some() {
        return None;
    }
    let is_ignored = |pattern: &String| fits(pattern, &name) || fits(pattern, world.key.as_str());
    if !is_wanted || !is_main && settings.auto_import_ignore.iter().any(is_ignored) {
        return None;
    }
    let mut entry = Entry::new(name, world.key.clone(), world.environment);
    entry.identity = world.identity;
    entry.seed = Some(world.seed);
    Some(entry)
}

/// The worlds the start has to load.
pub fn loads(view: &View) -> Vec<Load> {
    if view.is_closed {
        return Vec::new();
    }
    let due = view.worlds().iter().filter(|world| {
        let is_loading = world.entry.properties.loading.auto_load;
        is_loading
            && world.status == Status::Unloaded(Why::NotYet)
            && !world.entry.key.is_main()
            && view
                .claims
                .of(&world.entry.name, &world.entry.key)
                .is_none()
    });
    due.map(|world| Load::new(world.entry.key.clone(), &world.entry.name, Check::Folder))
        .collect()
}

/// Lets the worlds rest that the start would load beyond `world.most-loaded`, so that a visitor loads
/// them; answers how many. Those that no visitor loads are loaded in any case.
pub fn let_rest(view: &mut View) -> usize {
    let most = usize::try_from(view.settings.world.most_loaded).unwrap_or(usize::MAX);
    if most == 0 {
        return 0;
    }
    let is_loaded = |world: &&World| world.status.number().is_some() && !world.entry.key.is_main();
    let there = view.worlds().iter().filter(is_loaded).count();
    let due = loads(view).into_iter().map(|load| load.key().clone());
    let is_visited = |key: &Key| {
        let world = view.get(key).map(|world| &world.entry.properties.loading);
        world.is_none_or(|loading| loading.load_on_visit != Visit::No)
    };
    let (visited, first): (Vec<_>, Vec<_>) = due.partition(is_visited);
    let left = most.saturating_sub(there + first.len());
    let beyond = visited.get(left..).unwrap_or_default();
    for key in beyond {
        view.set_status(key, Status::Unloaded(Why::Empty));
    }
    beyond.len()
}

/// One of them cannot even be tried. Answers what an operator has to know.
pub fn cannot_load(view: &mut View, key: &Key, why: Message) -> Message {
    cannot_open(view, key, &why);
    let name = view.get(key).map_or(key.short(), |world| &world.entry.name);
    let name = Message::text(name);
    Message::new("work.load.failed").arg(name).arg(why)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::settings::Settings;

    use super::*;

    fn arrival(key: &str, identity: u128) -> Arrival {
        let number = WorldNumber {
            index: 4,
            generation: 1,
        };
        Arrival {
            key: Key::parse(key).unwrap(),
            number,
            usual_name: "world_nether".into(),
            identity: Some(Identity(identity)),
            environment: Environment::Nether,
            seed: 5,
        }
    }

    #[test]
    fn worlds_from_elsewhere_are_taken_in_as_the_settings_say() {
        let names = |change: fn(&mut Settings)| {
            let mut settings = Settings::default();
            change(&mut settings);
            let mut view = View::new(Arc::new(settings), Vec::new());
            for key in ["the_nether", "plot_7", "sky:islands"] {
                assert_eq!(arrive(&mut view, &arrival(key, 1)), None);
            }
            let names = view.worlds().iter().map(|world| {
                assert!(world.is_open() && world.entry.seed == Some(5));
                world.entry.name.to_string()
            });
            names.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(names(|_| ()), "plot_7 world_nether sky_islands");
        let ignored = names(|settings| {
            settings.world.auto_import_ignore = vec!["PLOT_*".into(), "sky:*".into()];
        });
        assert_eq!(ignored, "world_nether");
        assert_eq!(
            names(|settings| settings.world.auto_import_default_worlds = false),
            "plot_7 sky_islands"
        );
        assert_eq!(
            names(|settings| settings.world.auto_import_3rd_party_worlds = false),
            "world_nether"
        );
    }

    #[test]
    fn a_known_world_opens_and_another_folder_in_its_place_is_named() {
        let mut view = View::default();
        let mut entry = Entry::new("Arena", Key::parse("arena").unwrap(), Environment::Normal);
        entry.properties.play.pvp = false;
        view.put(entry);
        assert_eq!(arrive(&mut view, &arrival("arena", 1)), None);
        let first = view.worlds()[0].clone();
        assert!(first.is_open() && !first.entry.properties.play.pvp);
        assert_eq!(first.entry.environment, Environment::Nether);
        assert_eq!(arrive(&mut view, &arrival("arena", 1)), None);
        assert!(Arc::ptr_eq(&first.entry, &view.worlds()[0].entry));
        assert!(arrive(&mut view, &arrival("arena", 2)).is_some());
        assert_eq!(view.worlds()[0].entry.identity, Some(Identity(2)));
    }

    #[test]
    fn a_star_stands_for_anything() {
        for (pattern, text, fit) in [
            ("plot_*", "plot_7", true),
            ("plot_*", "plot_", true),
            ("plot_*", "my_plot_7", false),
            ("*", "", true),
            ("", "a", false),
            ("a*b*c", "a_bb_b_c", true),
            ("a*b*c", "a_bb_b_cd", false),
            ("Arena", "arena", true),
        ] {
            assert_eq!(fits(pattern, text), fit, "{pattern} {text}");
        }
    }

    #[test]
    fn worlds_beyond_the_limit_rest_until_somebody_comes() {
        let key = |name| Key::parse(name).unwrap();
        let mut settings = Settings::default();
        settings.world.most_loaded = 2;
        let mut view = View::new(Arc::new(settings), Vec::new());
        for name in ["a", "b", "c", "the_end"] {
            view.put(Entry::new(name, key(name), Environment::Normal));
        }
        view.edit(&key("c"), |entry| {
            entry.properties.loading.load_on_visit = Visit::No;
        });
        assert_eq!(let_rest(&mut view), 1);
        let due: Vec<_> = loads(&view)
            .iter()
            .map(|load| load.key().short().to_owned())
            .collect();
        assert_eq!(due, ["a", "c"]);
        assert!(view.is_resting(&key("b")) && let_rest(&mut view) == 0);
    }

    #[test]
    fn the_start_loads_what_is_to_be_loaded() {
        let mut view = View::default();
        for name in ["a", "b", "c", "the_end"] {
            let key = Key::parse(name).unwrap();
            view.put(Entry::new(name, key, Environment::Normal));
        }
        let key = |name| Key::parse(name).unwrap();
        view.edit(&key("a"), |entry| {
            entry.properties.loading.auto_load = false;
        });
        view.set_status(&key("b"), Status::Opening);
        assert_eq!(loads(&view).len(), 1);
        cannot_load(&mut view, &key("c"), Message::text("no folder"));
        assert!(loads(&view).is_empty());
        view.set_status(&key("c"), Status::Unloaded(Why::NotYet));
        view.is_closed = true;
        assert!(loads(&view).is_empty());
    }
}
