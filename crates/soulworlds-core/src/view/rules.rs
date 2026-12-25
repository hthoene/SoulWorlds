//! What handlers ask about a world, and which handlers it takes. A new rule is one line in
//! [`RULES`].

use std::fmt;

use crate::world::Entry;
use crate::world::property::PortalForm;

/// Something a world does not do as the game does. The number is that of its bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Players do not get hungry.
    NoHunger,
    /// Health does not come back by itself in peaceful.
    NoHealing,
    /// Players cannot hurt each other.
    NoFighting,
    /// There is no rain and no thunder.
    NoWeather,
    /// Advancements cannot be earned.
    NoAdvancements,
    /// No portal to the Nether can be lit.
    NoNetherPortals,
    /// No portal to the End can be completed.
    NoEndPortals,
    /// New beings have to be looked at one by one.
    PicksBeings,
    /// Only so many players may be here.
    HasLimit,
    /// Coming here costs something.
    HasFee,
    /// There are worlds one cannot go to from here.
    HasBlacklist,
    /// Players may fly in every game mode.
    LetsFly,
}

/// A topic of handlers that rest as long as no loaded world needs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Food.
    Hunger,
    /// Health that comes back.
    Healing,
    /// Damage between players.
    Fighting,
    /// Rain and thunder that begin.
    Weather,
    /// Advancements.
    Advancements,
    /// The game's portals that are lit or completed.
    Lighting,
    /// Beings that appear.
    Beings,
    /// Teleports of other plugins and of the game.
    Teleports,
    /// Nether and End portals the server alone would treat otherwise.
    Links,
    /// Game modes that change, which ends the permission to fly.
    Flight,
    /// Steps of players, for the portals of worlds.
    Portals,
    /// The same for players who ride.
    Riding,
    /// Beings and vehicles in portals.
    PortalBeings,
    /// Buckets, flint and steel in portals.
    Filling,
    /// Purple blocks in portals that would break without a frame.
    Purple,
    /// Water and lava in portals that would run out.
    Fluids,
    /// Game modes that change, if each has inventories of its own.
    GameModes,
    /// Where players leave a world, if it remembers that.
    LastPlaces,
}

/// A rule, the handlers it takes, and when it holds.
type Row = (Rule, Need, fn(&Entry) -> bool);

const RULES: &[Row] = &[
    (Rule::NoHunger, Need::Hunger, |world| {
        !world.properties.play.hunger
    }),
    (Rule::NoHealing, Need::Healing, |world| {
        !world.properties.play.auto_heal
    }),
    (Rule::NoFighting, Need::Fighting, |world| {
        !world.properties.play.pvp
    }),
    (Rule::NoWeather, Need::Weather, |world| {
        !world.properties.play.allow_weather
    }),
    (Rule::NoAdvancements, Need::Advancements, |world| {
        !world.properties.play.allow_advancement_grant
    }),
    (Rule::NoNetherPortals, Need::Lighting, |world| {
        let form = world.properties.travel.portal_form;
        matches!(form, PortalForm::None | PortalForm::End)
    }),
    (Rule::NoEndPortals, Need::Lighting, |world| {
        let form = world.properties.travel.portal_form;
        matches!(form, PortalForm::None | PortalForm::Nether)
    }),
    (Rule::PicksBeings, Need::Beings, |world| {
        // The server's own numbers hold back only what appears by itself, not what comes out of
        // spawners, eggs and structures.
        !world.properties.spawning.lets_all()
    }),
    (Rule::HasLimit, Need::Teleports, |world| {
        world.properties.access.player_limit >= 0
    }),
    (Rule::HasFee, Need::Teleports, |world| {
        let access = &world.properties.access;
        access.entryfee_enabled && access.entryfee_amount > 0.0
    }),
    (Rule::HasBlacklist, Need::Teleports, |world| {
        !world.properties.access.world_blacklist.is_empty()
    }),
    (Rule::LetsFly, Need::Flight, |world| {
        world.properties.play.allow_flight
    }),
];

/// The rules that hold in a world, one bit for each.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Rules(u32);

impl Rules {
    /// Everything is as in the game.
    pub const NONE: Self = Self(0);

    /// Those of a world.
    pub fn of(world: &Entry) -> Self {
        let holding = RULES.iter().filter(|(.., holds)| holds(world));
        Self(holding.fold(0, |bits, (rule, ..)| bits | 1 << *rule as u32))
    }

    /// Whether a rule holds.
    #[inline]
    pub const fn has(self, rule: Rule) -> bool {
        self.0 & 1 << rule as u32 != 0
    }
}

impl fmt::Debug for Rules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let holding = RULES.iter().filter(|(rule, ..)| self.has(*rule));
        f.debug_set()
            .entries(holding.map(|(rule, ..)| rule))
            .finish()
    }
}

/// Which handlers it takes: a set of [`Need`]s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs(u32);

impl Needs {
    /// These and what a world with such rules needs.
    #[must_use]
    pub fn with(self, rules: Rules) -> Self {
        let holding = RULES.iter().filter(|(rule, ..)| rules.has(*rule));
        holding.fold(self, |needs, (_, need, _)| needs.and(*need))
    }

    /// These and one more, such as one that comes from a setting.
    #[must_use]
    pub const fn and(self, need: Need) -> Self {
        Self(self.0 | 1 << need as u32)
    }

    /// These but for one that a setting switches off.
    #[must_use]
    pub const fn without(self, need: Need) -> Self {
        Self(self.0 & !(1 << need as u32))
    }

    /// Whether these handlers have to be awake.
    pub const fn has(self, need: Need) -> bool {
        self.0 & 1 << need as u32 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name::new_world;
    use crate::world::Environment;
    use crate::world::property::{self, Beings, Rate};

    #[test]
    fn a_property_makes_a_rule_and_the_rule_wakes_handlers() {
        let (name, key) = new_world("arena").unwrap();
        let world = Entry::new(name, key, Environment::Normal);
        assert_eq!(Rules::of(&world), Rules::NONE);
        for (property, value, rules, need) in [
            ("hunger", "false", &[Rule::NoHunger][..], Need::Hunger),
            ("auto-heal", "false", &[Rule::NoHealing], Need::Healing),
            ("pvp", "false", &[Rule::NoFighting], Need::Fighting),
            ("allow-weather", "false", &[Rule::NoWeather], Need::Weather),
            (
                "allow-advancement-grant",
                "false",
                &[Rule::NoAdvancements],
                Need::Advancements,
            ),
            (
                "portal-form",
                "nether",
                &[Rule::NoEndPortals],
                Need::Lighting,
            ),
            (
                "portal-form",
                "end",
                &[Rule::NoNetherPortals],
                Need::Lighting,
            ),
            (
                "portal-form",
                "none",
                &[Rule::NoNetherPortals, Rule::NoEndPortals],
                Need::Lighting,
            ),
            ("allow-flight", "true", &[Rule::LetsFly], Need::Flight),
            ("player-limit", "0", &[Rule::HasLimit], Need::Teleports),
            (
                "world-blacklist",
                "lobby",
                &[Rule::HasBlacklist],
                Need::Teleports,
            ),
        ] {
            let mut world = world.clone();
            let found = property::find(property).unwrap();
            assert_eq!(found.set(&mut world.properties, value), Ok(()));
            let holding = Rules::of(&world);
            for (rule, ..) in RULES {
                assert_eq!(
                    holding.has(*rule),
                    rules.contains(rule),
                    "{property} {rule:?}"
                );
            }
            let needs = Needs::default().with(holding);
            assert_eq!(needs, Needs::default().and(need), "{property}");
            assert!(needs.has(need));
        }
    }

    #[test]
    fn a_fee_of_nothing_is_none() {
        let (name, key) = new_world("arena").unwrap();
        let mut world = Entry::new(name, key, Environment::Normal);
        world.properties.access.entryfee_enabled = true;
        assert!(!Rules::of(&world).has(Rule::HasFee));
        world.properties.access.entryfee_amount = 0.5;
        assert!(Rules::of(&world).has(Rule::HasFee));
    }

    #[test]
    fn beings_are_looked_at_only_where_some_may_not_appear() {
        let (name, key) = new_world("arena").unwrap();
        let picks = |change: fn(&mut Entry)| {
            let mut world = Entry::new(name.clone(), key.clone(), Environment::Normal);
            change(&mut world);
            Rules::of(&world).has(Rule::PicksBeings)
        };
        assert!(!picks(
            |world| world.properties.spawning[Beings::Monster].tick_rate = Rate::Number(9)
        ));
        assert!(picks(
            |world| world.properties.spawning[Beings::Monster].spawn = false
        ));
        assert!(picks(
            |world| world.properties.spawning[Beings::Misc].spawn = false
        ));
        assert!(picks(|world| {
            world.properties.spawning[Beings::Animal].exceptions = ["minecraft:cow".into()].into();
        }));
    }
}
