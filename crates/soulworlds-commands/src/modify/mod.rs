//! What holds in a world: showing and changing it.

use crate::Command;

/// Who may change properties, and so also sees hidden worlds.
pub const NODE: &str = "soulworlds.core.modify";
/// Who may see them.
pub const INFO: &str = "soulworlds.core.info";

soulkit::area! { Command: change, info }
