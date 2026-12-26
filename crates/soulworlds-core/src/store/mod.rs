//! The files of the plugin's folder.
//!
//! | Module | For |
//! |---|---|
//! | `worlds` | `worlds.toml` as text: reading it, and bringing changes into it |
//! | `anchors`, `links`, `portals`, `groups` | `anchors.toml`, `links.toml`, `portals.toml`, `groups.toml` |
//! | `names` | what these have in common |
//! | `changes` | `inventories/changes.toml` |
//! | `versions` | the last versions of a file |
//! | `known` | [`Known`]: the state in force and the files behind it |
//!
//! What stands in a file and is not understood stays there. Only what has changed in memory is
//! written, so comments, order and whatever somebody has edited meanwhile stay as well.

mod anchors;
mod changes;
mod groups;
mod known;
mod links;
mod names;
mod portals;
mod versions;
mod worlds;

pub use changes::Changes;
pub use known::{Configured, Files, Known, Renewed, Written, closed};
pub(crate) use names::{names_from_text, names_to_text};
pub use worlds::{Change, FILE, What, entry_from_text, entry_to_text};
