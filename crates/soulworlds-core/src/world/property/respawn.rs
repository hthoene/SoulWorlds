//! Where somebody comes back who has died in a world, and the place everybody arrives at.

use super::kind::{OneWorld, OrNothing, Switch};
use super::{Properties, properties};

properties! {
    /// Where somebody comes back who has died in a world, and the place everybody arrives at.
    pub struct Respawn of Properties, |at| at.respawn, {
        /// The world somebody comes back in who has died here, by name or key. Empty: the settings
        /// decide.
        respawn_world: Box<str> = Box::default() => OrNothing(OneWorld),
        /// Whether somebody who has died here comes back at their bed.
        bed_respawn: bool = true => Switch,
        /// Whether somebody who has died here comes back at their respawn anchor.
        anchor_respawn: bool = true => Switch,
        /// Whether an unsafe spawn is moved to the nearest safe place.
        adjust_spawn: bool = true => Switch,
    }
}
