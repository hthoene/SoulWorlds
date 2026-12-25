//! Which beings are removed from a world.

use crate::world::property::{Beings, Spawning};

/// What shall go. Players never do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purge {
    /// All beings of these kinds; `None`: those that may not appear in the world.
    pub kinds: Option<Vec<Beings>>,
    /// Also those with a name, tamed ones, and those that carry something of a player.
    pub with_named: bool,
}

impl Purge {
    /// Whether a being such as `minecraft:zombie` is meant.
    pub fn takes(&self, spawning: &Spawning, beings: Beings, being: &str) -> bool {
        let is_meant = match &self.kinds {
            Some(kinds) => kinds.contains(&beings),
            None => !spawning.lets(beings, being),
        };
        is_meant && being != "minecraft:player"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_stay_whatever_is_asked_for() {
        let mut spawning = Spawning::default();
        spawning[Beings::Misc].spawn = false;
        spawning[Beings::Monster].exceptions = ["minecraft:zombie".into()].into();
        let mut purge = Purge {
            kinds: None,
            with_named: true,
        };
        assert!(purge.takes(&spawning, Beings::Misc, "minecraft:armor_stand"));
        assert!(purge.takes(&spawning, Beings::Monster, "minecraft:zombie"));
        assert!(!purge.takes(&spawning, Beings::Monster, "minecraft:husk"));
        purge.kinds = Some(vec![Beings::Misc]);
        assert!(purge.takes(&spawning, Beings::Misc, "minecraft:item"));
        assert!(!purge.takes(&spawning, Beings::Monster, "minecraft:zombie"));
        assert!(!purge.takes(&spawning, Beings::Misc, "minecraft:player"));
    }
}
