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
