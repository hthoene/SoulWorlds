//! The values of placeholders: `%soulworlds_<name>[_<world>]%`.

use crate::group::{Group, Shares};
use crate::name::Key;
use crate::named::Named as _;
use crate::view::{View, World};
use crate::world::property;

/// The ticks of a day, which begins at six in the morning.
const DAY: i64 = 24_000;
const DAWN: i64 = 6_000;
const HOUR: i64 = 1_000;

/// What only the server knows. Asked from any thread, so nothing here waits.
pub trait Around {
    /// Whether a world is loaded that SoulWorlds does not know.
    fn is_loaded(&self, world: &Key) -> bool;
    /// The names of the players in a world.
    fn people(&self, world: &Key) -> Vec<String>;
    /// The ticks since the first morning, if the world is loaded.
    fn time(&self, world: &Key) -> Option<i64>;
    /// `clear`, `rain` or `thunder`, if the world is loaded.
    fn weather(&self, world: &Key) -> Option<&'static str>;
    /// The difficulty, if the world is loaded.
    fn difficulty(&self, world: &Key) -> Option<&'static str>;
}

/// Who asks, and what is known.
pub struct Asked<'a> {
    /// The worlds.
    pub view: &'a View,
    /// The world of the player it is about, if there is one.
    pub world: Option<&'a Key>,
    /// The server.
    pub around: &'a dyn Around,
}

impl std::fmt::Debug for Asked<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asked")
            .field("world", &self.world)
            .finish_non_exhaustive()
    }
}

/// A name with an answer.
#[derive(Clone, Copy, Debug)]
pub struct Placeholder {
    /// What stands behind `soulworlds_`.
    pub name: &'static str,
    /// What it answers, for the documentation.
    pub about: &'static str,
    answer: Answer,
}

#[derive(Clone, Copy)]
enum Answer {
    /// A property of a world by its name.
    Property(&'static str),
    /// Something else of a known world.
    World(fn(&World, &Asked<'_>) -> Option<String>),
    /// Of a world, with a word before its name.
    With(fn(&World, &str, &Asked<'_>) -> Option<String>),
    /// Whether it is loaded, which can be said of worlds nobody knows as well.
    IsLoaded,
    /// Of a group.
    Group(fn(&Group, &Asked<'_>) -> String),
}

impl std::fmt::Debug for Answer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Answer")
    }
}

const fn property(name: &'static str, property: &'static str, about: &'static str) -> Placeholder {
    let answer = Answer::Property(property);
    Placeholder {
        name,
        about,
        answer,
    }
}

const fn world(
    name: &'static str,
    about: &'static str,
    answer: fn(&World, &Asked<'_>) -> Option<String>,
) -> Placeholder {
    let answer = Answer::World(answer);
    Placeholder {
        name,
        about,
        answer,
    }
}

const fn group(
    name: &'static str,
    about: &'static str,
    answer: fn(&Group, &Asked<'_>) -> String,
) -> Placeholder {
    let answer = Answer::Group(answer);
    Placeholder {
        name,
        about,
        answer,
    }
}

fn spawns(world: &World, kind: property::Beings) -> Option<String> {
    Some(world.entry.properties.spawning[kind].spawn.to_string())
}

fn time(world: &World, pattern: &str, asked: &Asked<'_>) -> Option<String> {
    let ticks = asked.around.time(&world.entry.key)?;
    clock(ticks, pattern)
}

impl Placeholder {
    /// All of them. Of two that begin alike the longer one stands first.
    pub const ALL: &'static [Self] = &[
        world(
            "alias",
            "Its alias with colours, or its name",
            |world, _| Some(world.entry.shown().to_owned()),
        ),
        world("animalspawn", "Whether animals may appear", |world, _| {
            spawns(world, property::Beings::Animal)
        }),
        property(
            "autoheal",
            "auto-heal",
            "Whether players heal by themselves",
        ),
        property(
            "blacklist",
            "world-blacklist",
            "The worlds nobody goes to from here",
        ),
        property(
            "currency",
            "entryfee-currency",
            "What the entry fee is paid in",
        ),
        world("difficulty", "The difficulty", |world, asked| {
            let there = asked.around.difficulty(&world.entry.key);
            there.map(str::to_owned).or_else(|| of(world, "difficulty"))
        }),
        property(
            "entryfee",
            "entryfee-enabled",
            "Whether coming in costs something",
        ),
        world(
            "environment",
            "`normal`, `nether` or `the_end`",
            |world, _| Some(world.entry.environment.word().to_owned()),
        ),
        property("flight", "allow-flight", "Whether players may fly"),
        property("gamemode", "gamemode", "The game mode"),
        world(
            "generators",
            "The generator, empty for the game's own",
            |world, _| Some(world.entry.generator.to_string()),
        ),
        group("group_name", "The name of the group", |group, _| {
            group.name().to_owned()
        }),
        group("group_worlds", "Its worlds", |group, _| {
            let worlds = group.worlds.iter().map(crate::group::Worlds::text);
            worlds.collect::<Vec<_>>().join(", ")
        }),
        group(
            "group_shares",
            "What is the same in all of them",
            |group, _| shares(group.shares),
        ),
        group(
            "group_players",
            "The names of the players in its worlds",
            |group, asked| people(group, asked).join(", "),
        ),
        group("group_playercount", "How many these are", |group, asked| {
            people(group, asked).len().to_string()
        }),
        property("hunger", "hunger", "Whether players get hungry"),
        Self {
            name: "isloaded",
            about: "Whether it is loaded",
            answer: Answer::IsLoaded,
        },
        world("key", "Its key, such as `minecraft:arena`", |world, _| {
            Some(world.entry.key.to_string())
        }),
        Self {
            name: "meta",
            about: "`meta_<key>`: the text with this key",
            answer: Answer::With(|world, key, _| world.entry.meta.get(key).map(str::to_owned)),
        },
        world(
            "monstersspawn",
            "Whether monsters may appear",
            |world, _| spawns(world, property::Beings::Monster),
        ),
        world("name", "Its name", |world, _| {
            Some(world.entry.name.to_string())
        }),
        world(
            "playercount",
            "How many players are in it",
            |world, asked| Some(asked.around.people(&world.entry.key).len().to_string()),
        ),
        property(
            "playerlimit",
            "player-limit",
            "How many may be in it, `-1` for any number",
        ),
        property("price", "entryfee-amount", "How much the entry fee is"),
        property("pvp", "pvp", "Whether players may fight each other"),
        world("seed", "Its seed", |world, _| {
            Some(world.entry.seed?.to_string())
        }),
        world(
            "time_12h",
            "The time of day as `06:30 PM`",
            |world, asked| time(world, "hh:mm a", asked),
        ),
        world("time_24h", "The time of day as `18:30`", |world, asked| {
            time(world, "HH:mm", asked)
        }),
        Self {
            name: "time",
            about: "The ticks of this day; `time_<format>`: the time as `HH:mm:ss` or `hh:mm a` say",
            answer: Answer::With(|world, pattern, asked| {
                if pattern.is_empty() {
                    let ticks = asked.around.time(&world.entry.key)?;
                    return Some(ticks.rem_euclid(DAY).to_string());
                }
                time(world, pattern, asked)
            }),
        },
        world(
            "type",
            "`flat` for a flat world, else `normal`",
            |world, _| {
                let is_flat = &*world.entry.generator == "flat";
                Some(if is_flat { "flat" } else { "normal" }.to_owned())
            },
        ),
        world("weather", "`clear`, `rain` or `thunder`", |world, asked| {
            asked.around.weather(&world.entry.key).map(str::to_owned)
        }),
        world("world_groups", "The groups it is in", |world, asked| {
            let groups = groups(world, asked.view).map(crate::named::Named::name);
            Some(groups.collect::<Vec<_>>().join(", "))
        }),
    ];

    /// What `%soulworlds_<text>%` stands for. `None`: nothing is known by it, and it stays as it is
    /// written.
    pub fn read(text: &str, asked: &Asked<'_>) -> Option<String> {
        let mut all = Self::ALL.iter();
        let (one, rest) = all.find_map(|one| {
            let rest = text.strip_prefix(one.name)?;
            let rest = rest.strip_prefix('_').or(rest.is_empty().then_some(""));
            Some((one, rest?))
        })?;
        one.of(rest, asked)
    }

    fn of(&self, rest: &str, asked: &Asked<'_>) -> Option<String> {
        let here = || asked.world.and_then(|key| asked.view.get(key));
        let named = |name: &str| match unquoted(name) {
            "" => here(),
            name => asked.view.find(name),
        };
        match self.answer {
            Answer::Property(name) => of(named(rest)?, name),
            Answer::World(answer) => answer(named(rest)?, asked),
            Answer::With(answer) => {
                // The longest world that fits, so that a word may have an underscore as well.
                let splits = rest.match_indices('_').map(|(at, _)| at);
                let splits = splits.map(|at| (&rest[..at], &rest[at + 1..]));
                let world =
                    |(word, name): (&str, &str)| Some((named_only(asked, name)?, word.to_owned()));
                let found = splits.filter_map(world).next();
                let (world, word) = match found {
                    Some(found) => found,
                    None if named_only(asked, rest).is_some() => (named(rest)?, String::new()),
                    None => (here()?, rest.to_owned()),
                };
                answer(world, unquoted(&word), asked)
            }
            Answer::IsLoaded => {
                let foreign = || match unquoted(rest) {
                    // Whoever is in a world sees that it is.
                    "" => asked.world.is_some(),
                    name => Key::parse(name).is_some_and(|key| asked.around.is_loaded(&key)),
                };
                let is_loaded = named(rest).map_or_else(foreign, World::is_open);
                (!rest.is_empty() || asked.world.is_some()).then(|| is_loaded.to_string())
            }
            Answer::Group(answer) => {
                if !asked.view.has_inventories {
                    return None;
                }
                let group = match unquoted(rest) {
                    "" => groups(here()?, asked.view).next(),
                    name => asked.view.groups().find(name),
                };
                Some(answer(group?, asked))
            }
        }
    }
}

fn named_only<'a>(asked: &Asked<'a>, name: &str) -> Option<&'a World> {
    let name = unquoted(name);
    (!name.is_empty()).then(|| asked.view.find(name))?
}

/// A property as commands show it.
fn of(world: &World, name: &str) -> Option<String> {
    Some(property::find(name)?.get(&world.entry.properties))
}

fn unquoted(text: &str) -> &str {
    let inside = text
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'));
    inside.unwrap_or(text)
}

fn groups<'a>(world: &'a World, view: &'a View) -> impl Iterator<Item = &'a Group> {
    let entry = &world.entry;
    let all = view.groups().all().iter().map(|group| &**group);
    all.filter(|group| group.has(&entry.name, &entry.key))
}

fn shares(shares: Shares) -> String {
    shares.names().join(", ")
}

fn people(group: &Group, asked: &Asked<'_>) -> Vec<String> {
    let worlds = asked.view.worlds().iter().map(|world| &world.entry);
    let worlds = worlds.filter(|entry| group.has(&entry.name, &entry.key));
    let mut all: Vec<_> = worlds
        .flat_map(|entry| asked.around.people(&entry.key))
        .collect();
    all.sort_unstable();
    all
}

/// The time of day as a pattern says: `H` and `h` hours of 24 and 12, `m`, `s`, `a` for `AM` and
/// `PM`; twice the same letter for two digits, and what stands between `'` as it is. `None` if there
/// is another letter.
fn clock(ticks: i64, pattern: &str) -> Option<String> {
    let ticks = (ticks + DAWN).rem_euclid(DAY);
    let (hour, seconds) = (ticks / HOUR, ticks % HOUR * 3600 / HOUR);
    let mut text = String::new();
    let mut rest = pattern;
    while let Some(letter) = rest.chars().next() {
        if letter == '\'' {
            let (inside, after) = rest[1..].split_once('\'')?;
            text.push_str(if inside.is_empty() { "'" } else { inside });
            rest = after;
            continue;
        }
        let after = rest.trim_start_matches(letter);
        let count = (rest.len() - after.len()) / letter.len_utf8();
        let number = match letter {
            'H' => hour,
            'k' => (hour + 23) % 24 + 1,
            'h' => (hour + 11) % 12 + 1,
            'K' => hour % 12,
            'm' => seconds / 60,
            's' => seconds % 60,
            'a' => {
                text.push_str(if hour < 12 { "AM" } else { "PM" });
                rest = after;
                continue;
            }
            _ if letter.is_ascii_alphabetic() => return None,
            _ => {
                text.push_str(&rest[..rest.len() - after.len()]);
                rest = after;
                continue;
            }
        };
        // Nobody needs more digits, and a text must not grow without a bound.
        let width = count.min(4);
        text.push_str(&format!("{number:0width$}"));
        rest = after;
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::view::{Status, WorldNumber};
    use crate::world::{Entry, Environment};

    struct Here;

    impl Around for Here {
        fn is_loaded(&self, world: &Key) -> bool {
            world.short() == "plot_7"
        }

        fn people(&self, world: &Key) -> Vec<String> {
            if world.short() == "my_arena" {
                vec!["Ben".to_owned(), "Anna".to_owned()]
            } else {
                Vec::new()
            }
        }

        fn time(&self, _: &Key) -> Option<i64> {
            Some(DAY + 12_500)
        }

        fn weather(&self, _: &Key) -> Option<&'static str> {
            Some("rain")
        }

        fn difficulty(&self, _: &Key) -> Option<&'static str> {
            None
        }
    }

    fn view() -> View {
        let mut entries: Vec<_> = ["my_arena", "arena", "arena_nether"]
            .map(|name| Entry::new(name, Key::parse(name).unwrap(), Environment::Normal))
            .into();
        entries[0].meta.set("red_team", "Anna").unwrap();
        entries[0].properties.look.alias = "&aHall".into();
        entries[1].properties.play.pvp = false;
        let mut view = View::new(Arc::default(), entries);
        let number = WorldNumber {
            index: 0,
            generation: 0,
        };
        view.set_status(&Key::parse("my_arena").unwrap(), Status::Open(number));
        view.has_inventories = true;
        let mut group = Group::new("games");
        group.worlds = vec![crate::group::Worlds::read("*arena").unwrap()];
        view.change_groups(|groups| groups.set(group));
        view
    }

    #[test]
    fn they_are_about_the_world_named_or_the_own() {
        let view = view();
        let own = Key::parse("my_arena").unwrap();
        let read = |text: &str, world| {
            let asked = Asked {
                view: &view,
                world,
                around: &Here,
            };
            Placeholder::read(text, &asked)
        };
        for (text, value) in [
            ("alias", "&aHall"),
            ("name", "my_arena"),
            ("key_arena_nether", "minecraft:arena_nether"),
            ("pvp", "true"),
            ("pvp_arena", "false"),
            ("pvp_\"arena\"", "false"),
            ("playercount", "2"),
            ("playercount_arena", "0"),
            ("playerlimit", "-1"),
            ("isloaded", "true"),
            ("isloaded_arena", "false"),
            ("isloaded_moon", "false"),
            ("isloaded_plot_7", "true"),
            ("meta_red_team", "Anna"),
            ("meta_red_team_my_arena", "Anna"),
            ("time", "12500"),
            ("time_arena", "12500"),
            ("time_12h", "06:30 PM"),
            ("time_24h_arena", "18:30"),
            ("time_HH:mm:ss_my_arena", "18:30:00"),
            ("time_h'h_'m", "6h_30"),
            ("weather", "rain"),
            ("type", "normal"),
            ("world_groups", "games"),
            ("group_name", "games"),
            ("group_worlds_games", "*arena"),
            ("group_players", "Anna, Ben"),
            ("group_playercount_games", "2"),
        ] {
            assert_eq!(read(text, Some(&own)).as_deref(), Some(value), "{text}");
        }
        for text in [
            "",
            "moon",
            "pvp_moon",
            "names",
            "time_yyyy",
            "meta_blue",
            "group_name_x",
        ] {
            assert_eq!(read(text, Some(&own)), None, "{text}");
        }
        assert_eq!(read("name", None), None);
        assert_eq!(read("name_arena", None).as_deref(), Some("arena"));
    }

    #[test]
    fn every_hour_has_its_name() {
        let hours = [
            (0, "6 6 AM"),
            (6000, "12 12 PM"),
            (18_000, "0 12 AM"),
            (17_999, "23 11 PM"),
        ];
        for (ticks, text) in hours {
            assert_eq!(clock(ticks, "H h a").as_deref(), Some(text));
        }
        assert_eq!(clock(0, "'"), None);
    }
}
