//! The last versions of a file, `versions/worlds.1.toml` being the newest.

use std::io::{self, ErrorKind};
use std::path::Path;
use std::{fs, path::PathBuf};

use soulkit::files;

/// The folder, below that of the plugin.
pub(super) const FOLDER: &str = "versions";
/// How many of each file are kept.
const MOST: u32 = 5;

/// Keeps a text a file is about to lose, unless it was kept last. Touches files.
pub(super) fn keep(folder: &Path, file: &str, text: &str) -> io::Result<()> {
    let path = |number: u32| -> PathBuf {
        let (name, kind) = file.rsplit_once('.').unwrap_or((file, "old"));
        folder.join(FOLDER).join(format!("{name}.{number}.{kind}"))
    };
    if fs::read_to_string(path(1)).is_ok_and(|kept| kept == text) {
        return Ok(());
    }
    for number in (1..MOST).rev() {
        match fs::rename(path(number), path(number + 1)) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    files::write(&path(1), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use soulkit::testing::folder;

    use super::*;

    #[test]
    fn the_last_five_are_kept() {
        let folder = folder("versions");
        for number in 1..=7 {
            keep(&folder, "worlds.toml", &number.to_string()).unwrap();
            keep(&folder, "worlds.toml", &number.to_string()).unwrap();
        }
        let read = |number| {
            let path = folder.join(format!("versions/worlds.{number}.toml"));
            fs::read_to_string(path).ok()
        };
        let kept: Vec<_> = (1..=6).map_while(read).collect();
        assert_eq!(kept, ["7", "6", "5", "4", "3"]);
    }
}
