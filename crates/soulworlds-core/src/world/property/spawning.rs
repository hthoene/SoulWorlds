//! Which beings appear in a world.

use std::ops::{Index, IndexMut};
use std::sync::{Arc, LazyLock};

use super::kind::{AnyRate, List, OneBeing, Rate, Switch};
use super::properties;

/// The kinds of beings the game counts apart from each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Beings {
    /// Monsters.
    Monster,
    /// Animals.
    Animal,
    /// Animals in water, such as squids and dolphins.
    WaterAnimal,
    /// Small fish.
    WaterAmbient,
    /// Glow squids.
    WaterUndergroundCreature,
    /// Bats.
    Ambient,
    /// Axolotls.
    Axolotl,
    /// What does not appear by itself: armour stands, boats, item frames, dropped items.
    Misc,
}

/// Which beings appear in a world, for each kind of them. Worlds share the same values until one
/// changes, since most never do.
#[derive(Clone, Debug, PartialEq)]
pub struct Spawning(Arc<[Spawn; 8]>);

properties! {
    /// Which beings of one kind appear in a world.
    pub struct Spawn of Spawn, |at| at, {
        /// Whether beings of this kind may appear.
        spawn: bool = true => Switch,
        /// Beings for which the opposite holds, such as minecraft:zombie.
        exceptions: Box<[Box<str>]> = Box::default() => List(OneBeing, 1000),
        /// Ticks from one round in which the game lets some appear to the next. @unset: not touched,
        /// @bukkit: the server's number. Without effect for misc.
        tick_rate: Rate = Rate::Unset => AnyRate,
        /// How many of the kind there may be. @unset: not touched, @bukkit: the server's number. Without
        /// effect for misc.
        spawn_limit: Rate = Rate::Unset => AnyRate,
    }
}

/// What is `misc` for the game and still may always appear unless it is named: what somebody loses
/// or throws, and what is only there for a moment.
const PASSING: &[&str] = &[
    "area_effect_cloud",
    "arrow",
    "breeze_wind_charge",
    "dragon_fireball",
    "egg",
    "ender_pearl",
    "evoker_fangs",
    "experience_bottle",
    "experience_orb",
    "eye_of_ender",
    "falling_block",
    "fireball",
    "firework_rocket",
    "fishing_bobber",
    "item",
    "leash_knot",
    "lightning_bolt",
    "lingering_potion",
    "llama_spit",
    "ominous_item_spawner",
    "shulker_bullet",
    "small_fireball",
    "snowball",
    "spectral_arrow",
    "splash_potion",
    "tnt",
    "trident",
    "wind_charge",
    "wither_skull",
    "player",
];

impl Beings {
    /// All of them, by the word commands and files use.
    pub const ALL: [(&'static str, Self); 8] = [
        ("monster", Self::Monster),
        ("animal", Self::Animal),
        ("water_animal", Self::WaterAnimal),
        ("water_ambient", Self::WaterAmbient),
        ("water_underground_creature", Self::WaterUndergroundCreature),
        ("ambient", Self::Ambient),
        ("axolotl", Self::Axolotl),
        ("misc", Self::Misc),
    ];

    /// The one with this word, in any case.
    pub fn parse(word: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find(|(own, _)| own.eq_ignore_ascii_case(word))
            .map(|(_, beings)| beings)
    }

    /// Its word.
    pub fn word(self) -> &'static str {
        Self::ALL[self as usize].0
    }
}

impl Default for Spawning {
    fn default() -> Self {
        static USUAL: LazyLock<Spawning> = LazyLock::new(|| Spawning(Arc::default()));
        USUAL.clone()
    }
}

impl Spawning {
    /// Whether a being, such as `minecraft:zombie`, may appear.
    pub fn lets(&self, beings: Beings, being: &str) -> bool {
        let kind = &self[beings];
        let is_named = kind.exceptions.iter().any(|one| **one == *being);
        let passes = || {
            let name = being.strip_prefix("minecraft:");
            beings == Beings::Misc && name.is_some_and(|name| PASSING.contains(&name))
        };
        kind.spawn != is_named || (!kind.spawn && passes())
    }

    /// Whether everything may appear.
    pub fn lets_all(&self) -> bool {
        let is_open = |kind: &Spawn| kind.spawn && kind.exceptions.is_empty();
        self.0.iter().all(is_open)
    }

    /// All kinds with what holds for them.
    pub fn iter(&self) -> impl Iterator<Item = (Beings, &Spawn)> {
        Beings::ALL
            .into_iter()
            .map(|(_, beings)| (beings, &self[beings]))
    }
}

impl Index<Beings> for Spawning {
    type Output = Spawn;

    fn index(&self, beings: Beings) -> &Spawn {
        &self.0[beings as usize]
    }
}

impl IndexMut<Beings> for Spawning {
    fn index_mut(&mut self, beings: Beings) -> &mut Spawn {
        &mut Arc::make_mut(&mut self.0)[beings as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exceptions_turn_the_answer_round() {
        let mut spawning = Spawning::default();
        assert!(spawning.lets_all() && spawning.lets(Beings::Monster, "minecraft:zombie"));
        spawning[Beings::Monster].exceptions = ["minecraft:zombie".into()].into();
        assert!(!spawning.lets(Beings::Monster, "minecraft:zombie"));
        assert!(spawning.lets(Beings::Monster, "minecraft:husk") && !spawning.lets_all());
        spawning[Beings::Monster].spawn = false;
        assert!(spawning.lets(Beings::Monster, "minecraft:zombie"));
        assert!(!spawning.lets(Beings::Monster, "minecraft:husk"));
    }

    #[test]
    fn nobody_loses_items_unless_they_are_named() {
        let mut spawning = Spawning::default();
        spawning[Beings::Misc].spawn = false;
        assert!(!spawning.lets(Beings::Misc, "minecraft:armor_stand"));
        assert!(spawning.lets(Beings::Misc, "minecraft:item"));
        spawning[Beings::Misc].spawn = true;
        spawning[Beings::Misc].exceptions = ["minecraft:item".into()].into();
        assert!(!spawning.lets(Beings::Misc, "minecraft:item"));
    }

    #[test]
    fn each_kind_has_its_own_word_and_values() {
        let mut spawning = Spawning::default();
        for (at, (word, beings)) in Beings::ALL.into_iter().enumerate() {
            assert_eq!((beings.word(), Beings::parse(word)), (word, Some(beings)));
            spawning[beings].tick_rate = Rate::Number(u32::try_from(at).unwrap());
        }
        for (at, (beings, spawn)) in spawning.iter().enumerate() {
            assert_eq!(beings as usize, at);
            assert_eq!(spawn.tick_rate, Rate::Number(u32::try_from(at).unwrap()));
        }
    }
}
