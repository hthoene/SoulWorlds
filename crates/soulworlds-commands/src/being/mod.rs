//! Beings: which of them appear in a world, and removing them.

use crate::Command;

soulkit::area! { Command: purge, purge_all, spawn_info, spawn_modify }

/// Who may change which beings appear.
const NODE: &str = "soulworlds.core.entityspawnconfig.modify";
