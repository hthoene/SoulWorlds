//! The files of the plugin's folder.
//!
//! | Module | For |
//! |---|---|
//! | `worlds` | `worlds.toml` as text: reading it, and bringing changes into it |
//! | `anchors`, `links` | `anchors.toml`, `links.toml` |
//! | `names` | what these two have in common |
//! | `versions` | the last versions of a file |
//! | `known` | [`Known`]: the state in force and the files behind it |
//!
//! What stands in a file and is not understood stays there. Only what has changed in memory is
//! written, so comments, order and whatever somebody has edited meanwhile stay as well.

mod anchors;
mod known;
mod links;
mod names;
mod versions;
mod worlds;

pub use known::{Configured, Files, Known, Renewed, closed};
pub use worlds::{Change, FILE, What, entry_from_text, entry_to_text};
