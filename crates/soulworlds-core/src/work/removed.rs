//! What was known about worlds somebody has removed, a file for each in `work/removed/`. An import
//! gives the world its properties back.

use std::io::{self, ErrorKind};
use std::path::PathBuf;

use soulkit::folders;

use super::run::Around;
use crate::name::Key;
use crate::store::{entry_from_text, entry_to_text};
use crate::world::Entry;

/// The file of a world. No key has a `+` or a comma.
fn file(around: &Around<'_>, key: &Key) -> PathBuf {
    let name = key.as_str().replace(':', "+").replace('/', ",");
    let folder = around.places.work().join("removed");
    folder.join(format!("{name}.toml"))
}

/// Keeps what is known about a world.
pub(super) fn keep(around: &Around<'_>, entry: &Entry) -> io::Result<()> {
    let text = entry_to_text(entry);
    folders::write(around.disk, &file(around, &entry.key), text.as_bytes())
}

/// What was known about a world. A file that cannot be read counts as none: it is a convenience.
pub(super) fn read(around: &Around<'_>, key: &Key) -> Option<Entry> {
    let text = around.disk.read(&file(around, key)).ok()?;
    let entry = entry_from_text(str::from_utf8(&text).ok()?).ok()?;
    (entry.key == *key).then_some(entry)
}

/// The world is known again.
pub(super) fn forget(around: &Around<'_>, key: &Key) -> io::Result<()> {
    let file = file(around, key);
    match around.disk.remove_file(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(()) => around.disk.flush(file.parent().unwrap_or(&file)),
    }
}
