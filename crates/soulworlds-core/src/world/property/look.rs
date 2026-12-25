//! What players see of a world.

use super::kind::{Line, Switch};
use super::{Properties, properties};

properties! {
    /// What players see of a world.
    pub struct Look of Properties, |at| at.look, {
        /// The name players see, with colours such as &a or &#ffaa00.
        alias: Box<str> = Box::default() => Line,
        /// Whether the world is left out of lists for players and in front of their messages.
        hidden: bool = false => Switch,
    }
}
