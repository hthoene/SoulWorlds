//! The events, one file per topic: event in, question to the core, answer out.

use soulkit_server::sdk::{Concurrent, Load, Result};

use crate::plugin::SoulWorlds;

/// Subscribes to the events of a topic.
type Register = fn(&mut Load<SoulWorlds, Concurrent>) -> Result<()>;

/// All topics, by the function `register` of their file.
const TOPICS: &[Register] = &[];

/// Subscribes to all of them.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>) -> Result<()> {
    TOPICS.iter().try_for_each(|register| register(load))
}
