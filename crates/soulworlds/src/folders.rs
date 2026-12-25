//! Where the folders of worlds and our own lie.

use std::path::PathBuf;

use soulkit_server::sdk::{Result, World, data_dir};
use soulworlds_core::work::Places;

/// The world the server cannot do without.
pub const MAIN: &str = "minecraft:overworld";

/// The folders, as soon as the main world is there.
pub fn places() -> Result<Places> {
    Ok(Places {
        // The server runs in its own folder, and it names those of worlds from there.
        server: PathBuf::from("."),
        level: PathBuf::from(World::find(MAIN)?.folder()?),
        own: data_dir()?,
    })
}
