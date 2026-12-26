//! When a world is loaded, and how much of it.

use super::kind::{Distance, OneOf, Switch, Whole};
use super::{Properties, properties};

/// Whether somebody who wants to go to a world loads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Visit {
    /// If it was unloaded because it was empty, not if an operator has unloaded it.
    #[default]
    Auto,
    /// Always.
    Yes,
    /// Never.
    No,
}

const VISITS: OneOf<Visit> = OneOf(&[
    ("auto", Visit::Auto),
    ("true", Visit::Yes),
    ("false", Visit::No),
]);

properties! {
    /// When a world is loaded, and how much of it.
    pub struct Loading of Properties, |at| at.loading, {
        /// Whether the world is loaded when the server starts.
        auto_load: bool = true => Switch,
        /// Minutes without players, and without chunks a plugin or an operator holds, until the world is
        /// unloaded. Its clocks stand still then, and nothing grows. 0: never.
        unload_empty_after: u32 = 0 => Whole(0, 525_600),
        /// Whether somebody who wants to go there loads the world: true, false, or auto for yes if it was
        /// unloaded because it was empty.
        load_on_visit: Visit = Visit::Auto => VISITS,
        /// Kept as it is, without effect: the game holds no chunks at the spawn any more.
        keep_spawn_in_memory: bool = true => Switch,
        /// How many chunks far players see. 0: as the server says.
        view_distance: u8 = 0 => Distance,
        /// How many chunks around players are alive. 0: as the server says.
        simulation_distance: u8 = 0 => Distance,
    }
}
