//! How a world is played.

pub use soulkit::game_mode::GameMode;

use super::kind::{OneOf, Switch, Unset};
use super::{Properties, properties};

/// How hard it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Difficulty {
    /// Without monsters.
    Peaceful,
    /// Easy.
    Easy,
    /// Normal.
    Normal,
    /// Hard.
    Hard,
}

impl Difficulty {
    /// The number the game gives it.
    pub const fn number(self) -> u8 {
        self as u8
    }
}

const GAME_MODES: OneOf<GameMode> = OneOf(&[
    ("survival", GameMode::Survival),
    ("creative", GameMode::Creative),
    ("adventure", GameMode::Adventure),
    ("spectator", GameMode::Spectator),
]);

const DIFFICULTIES: OneOf<Difficulty> = OneOf(&[
    ("peaceful", Difficulty::Peaceful),
    ("easy", Difficulty::Easy),
    ("normal", Difficulty::Normal),
    ("hard", Difficulty::Hard),
    ("0", Difficulty::Peaceful),
    ("1", Difficulty::Easy),
    ("2", Difficulty::Normal),
    ("3", Difficulty::Hard),
]);

properties! {
    /// How a world is played.
    pub struct Play of Properties, |at| at.play, {
        /// The game mode everybody gets who arrives.
        gamemode: GameMode = GameMode::Survival => GAME_MODES,
        /// How hard it is. @unset: as the server says.
        difficulty: Option<Difficulty> = None => Unset(DIFFICULTIES),
        /// Whether players can hurt each other.
        pvp: bool = true => Switch,
        /// Whether players may fly in other modes than creative and spectator.
        allow_flight: bool = false => Switch,
        /// Whether players get hungry.
        hunger: bool = true => Switch,
        /// Whether health comes back by itself in peaceful.
        auto_heal: bool = true => Switch,
        /// Whether there is rain, snow and thunder.
        allow_weather: bool = true => Switch,
        /// Whether advancements can be earned here.
        allow_advancement_grant: bool = true => Switch,
    }
}
