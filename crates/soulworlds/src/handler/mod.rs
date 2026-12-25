//! The events, one file per topic: event in, question to the core, answer out.

mod teleports;

use soulkit_server::Wake;
use soulkit_server::sdk::{Concurrent, Load, Result};
use soulworlds_core::view::Need;

use crate::plugin::SoulWorlds;

/// Subscribes to the events of a topic, and says which of its handlers rest until a world needs
/// them.
type Register = fn(&mut Load<SoulWorlds, Concurrent>, &mut Wake<Need>) -> Result<()>;

/// All topics, by the function `register` of their file.
const TOPICS: &[Register] = &[teleports::register];

/// Subscribes to all of them.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    TOPICS.iter().try_for_each(|register| register(load, wake))
}
