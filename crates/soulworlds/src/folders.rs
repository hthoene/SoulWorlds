//! Where the folders of worlds and our own lie.

use std::io;
use std::path::{Path, PathBuf};

use soulkit::folders::{self, RealDisk};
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
        own: own(data_dir()?, Path::new(&World::find(MAIN)?.folder()?)),
    })
}

/// Our own folder for worlds. They come and go by renaming, which does not lead from one disk to
/// another: if ours is on another one, it is beside the worlds.
fn own(folder: PathBuf, level: &Path) -> PathBuf {
    let beside = level.join("soulworlds");
    let can_rename = || -> io::Result<bool> {
        folders::make(&RealDisk, &folder)?;
        let name = "soulworlds-looks-for-its-disk";
        folders::can_rename(&RealDisk, &level.join(name), &folder.join(name))
    };
    // Whoever has been there before stays: unfinished work lies there.
    if beside.is_dir() || matches!(can_rename(), Ok(false)) {
        beside
    } else {
        folder
    }
}
