//! What other plugins can do with SoulWorlds. SoulWorlds uses the same descriptions, so both sides
//! always fit together.
//!
//! The crate has no logic.

#![forbid(unsafe_code)]

use soulkit_api::Api;

/// The version of the interface, not that of the plugin.
pub const VERSION: (u32, u32) = (1, 0);

/// Calls the functions of SoulWorlds, and says whether it is there.
pub static SOULWORLDS: Api = Api::new("soulworlds", VERSION);
