//! What is set in a world itself and for the players in it, instead of being asked for by handlers:
//! what a world wants, and what has to be done when that changes.

pub mod border;
pub mod game;
mod purge;

use crate::access::{BYPASS_MODE, node};
use crate::settings::Settings;
use crate::view::View;
use crate::world::Entry;
use crate::world::property::{Beings, Difficulty, GameMode, Rate};

pub use purge::Purge;

/// The kinds of beings the game lets appear by itself: all but `misc`.
const NATURAL: usize = Beings::ALL.len() - 1;

/// What a world wants. `None`: the server decides, or another plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    difficulty: Option<Difficulty>,
    is_dry: bool,
    view: Option<u8>,
    simulation: Option<u8>,
    ticks: [Option<Rate>; NATURAL],
    limits: [Option<Rate>; NATURAL],
    mode: Option<GameMode>,
    flight: Option<bool>,
}

/// Something to do in a world. `None` takes back what an earlier order has set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// This difficulty; `None`: that of the main world.
    Difficulty(Option<Difficulty>),
    /// Rain and thunder end.
    ClearSky,
    /// How many chunks far players see.
    View(Option<u8>),
    /// How many chunks around players are alive.
    Simulation(Option<u8>),
    /// The ticks between two rounds in which some of a kind appear; 0 for none at all.
    Ticks(Beings, Option<u32>),
    /// How many of a kind there may be.
    Limit(Beings, Option<u32>),
    /// Everybody in the world gets what they would get on [arriving](arrival).
    Players,
}

impl Wanted {
    /// What a world of these wants.
    pub fn of(view: &View, world: &Entry) -> Self {
        let (properties, settings) = (&world.properties, &view.settings.world);
        let (play, loading) = (&properties.play, &properties.loading);
        let has_values = view.has_values(&world.key);
        let distance = |chunks: u8| (chunks > 0).then_some(chunks);
        let known = |rate: Rate| (rate != Rate::Unset).then_some(rate);
        let mut wanted = Self {
            difficulty: play.difficulty.filter(|_| has_values),
            is_dry: has_values && !play.allow_weather,
            view: distance(loading.view_distance),
            simulation: distance(loading.simulation_distance),
            mode: settings.enforce_gamemode.then_some(play.gamemode),
            flight: settings.enforce_flight.then_some(play.allow_flight),
            ..Self::default()
        };
        let slots = wanted.ticks.iter_mut().zip(&mut wanted.limits);
        for ((_, kind), (ticks, limit)) in properties.spawning.iter().zip(slots) {
            *ticks = if !kind.spawn && kind.exceptions.is_empty() {
                // The server need not even try.
                Some(Rate::Number(0))
            } else {
                known(kind.tick_rate).filter(|_| settings.apply_entity_spawn_rate)
            };
            *limit = known(kind.spawn_limit).filter(|_| settings.apply_entity_spawn_limit);
        }
        wanted
    }

    /// What has to be done so that a world has this instead of what it has had. `None`: it has just
    /// been loaded, and whoever comes gets the rest on arriving.
    pub fn orders(&self, before: Option<&Self>) -> Vec<Order> {
        let new = Self {
            mode: self.mode,
            flight: self.flight,
            ..Self::default()
        };
        let before = before.unwrap_or(&new);
        let mut orders = Vec::new();
        if self.difficulty != before.difficulty {
            orders.push(Order::Difficulty(self.difficulty));
        }
        if self.is_dry && !before.is_dry {
            orders.push(Order::ClearSky);
        }
        if self.view != before.view {
            orders.push(Order::View(self.view));
        }
        if self.simulation != before.simulation {
            orders.push(Order::Simulation(self.simulation));
        }
        let number = |rate| match rate {
            Some(Rate::Number(number)) => Some(number),
            _ => None,
        };
        for (at, (_, beings)) in Beings::ALL.into_iter().enumerate().take(NATURAL) {
            if self.ticks[at] != before.ticks[at] {
                orders.push(Order::Ticks(beings, number(self.ticks[at])));
            }
            if self.limits[at] != before.limits[at] {
                orders.push(Order::Limit(beings, number(self.limits[at])));
            }
        }
        let is_new = self.mode.is_some() && self.mode != before.mode;
        if is_new || (self.flight.is_some() && self.flight != before.flight) {
            orders.push(Order::Players);
        }
        orders
    }
}

/// What somebody gets who comes to a world, or is there when that changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrival {
    /// The game mode; `None`: they keep theirs.
    pub mode: Option<GameMode>,
    /// Whether they can fly in modes in which not everybody does; `None`: as before.
    pub flight: Option<bool>,
}

/// See [`Arrival`]. `may` says whether they have a permission.
pub fn arrival(settings: &Settings, world: &Entry, may: impl FnOnce(&str) -> bool) -> Arrival {
    let (settings, play) = (&settings.world, &world.properties.play);
    let keeps = settings.enforce_gamemode && may(&node(BYPASS_MODE, &world.name));
    Arrival {
        mode: (settings.enforce_gamemode && !keeps).then_some(play.gamemode),
        flight: settings.enforce_flight.then_some(play.allow_flight),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::name::new_world;
    use crate::world::Environment;

    fn world(change: impl FnOnce(&mut Entry)) -> Entry {
        let (name, key) = new_world("arena").unwrap();
        let mut world = Entry::new(name, key, Environment::Normal);
        change(&mut world);
        world
    }

    fn wanted(change: impl FnOnce(&mut Entry)) -> Wanted {
        Wanted::of(&View::default(), &world(change))
    }

    #[test]
    fn a_world_nobody_has_changed_wants_nothing_of_the_server() {
        let usual = wanted(|_| ());
        assert_eq!(usual.orders(None), []);
        assert_eq!(usual.orders(Some(&usual)), []);
    }

    #[test]
    fn what_changes_is_set_and_taken_back() {
        let usual = wanted(|_| ());
        let other = wanted(|world| {
            let properties = &mut world.properties;
            properties.play.difficulty = Some(Difficulty::Hard);
            properties.play.allow_weather = false;
            properties.loading.view_distance = 5;
            properties.spawning[Beings::Monster].spawn = false;
            properties.spawning[Beings::Animal].tick_rate = Rate::Number(7);
            properties.spawning[Beings::Animal].spawn_limit = Rate::Server;
            properties.spawning[Beings::Misc].spawn_limit = Rate::Number(7);
        });
        let set = [
            Order::Difficulty(Some(Difficulty::Hard)),
            Order::ClearSky,
            Order::View(Some(5)),
            Order::Ticks(Beings::Monster, Some(0)),
            Order::Ticks(Beings::Animal, Some(7)),
            Order::Limit(Beings::Animal, None),
        ];
        assert_eq!(other.orders(None), set);
        assert_eq!(other.orders(Some(&usual)), set);
        let back = [
            Order::Difficulty(None),
            Order::View(None),
            Order::Ticks(Beings::Monster, None),
            Order::Ticks(Beings::Animal, None),
            Order::Limit(Beings::Animal, None),
        ];
        assert_eq!(usual.orders(Some(&other)), back);
    }

    #[test]
    fn players_inside_get_a_new_mode_at_once() {
        let usual = wanted(|_| ());
        let creative = wanted(|world| world.properties.play.gamemode = GameMode::Creative);
        assert_eq!(creative.orders(None), []);
        assert_eq!(creative.orders(Some(&usual)), [Order::Players]);
        let flying = wanted(|world| world.properties.play.allow_flight = true);
        assert_eq!(flying.orders(Some(&usual)), [Order::Players]);
        let mut settings = Settings::default();
        settings.world.enforce_gamemode = false;
        settings.world.enforce_flight = false;
        let view = View::new(Arc::new(settings.clone()), Vec::new());
        let free = Wanted::of(&view, &world(|_| ()));
        assert_eq!(free.orders(Some(&creative)), []);
        let nothing = arrival(&settings, &world(|_| ()), |_| panic!("nobody has to ask"));
        assert_eq!(nothing, Arrival::default());
    }

    #[test]
    fn who_may_keeps_the_mode_but_not_the_flight() {
        let arena = world(|_| ());
        let settings = Settings::default();
        let gets = arrival(&settings, &arena, |_| false);
        assert_eq!(gets.mode, Some(GameMode::Survival));
        let gets = arrival(&settings, &arena, |node| {
            node == "soulworlds.bypass.gamemode.arena"
        });
        assert_eq!((gets.mode, gets.flight), (None, Some(false)));
    }

    #[test]
    fn shared_values_are_those_of_the_main_world() {
        let mut view = View::default();
        view.shares_values = true;
        let hard = |world: &mut Entry| world.properties.play.difficulty = Some(Difficulty::Hard);
        assert_eq!(Wanted::of(&view, &world(hard)).orders(None), []);
        let key = crate::name::Key::parse("overworld").unwrap();
        let mut main = Entry::new("world", key, Environment::Normal);
        hard(&mut main);
        let orders = Wanted::of(&view, &main).orders(None);
        assert_eq!(orders, [Order::Difficulty(Some(Difficulty::Hard))]);
    }
}
