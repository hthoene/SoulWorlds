//! What has to be finished if the server dies, as files `work/<number>.toml`.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use soulkit::files::Problem;
use soulkit::folders::{self, Disk};
use soulkit::message::Message;
use toml_edit::{Array, DocumentMut, Item, Value};

use super::place::Places;
use super::{KINDS, Operation};
use crate::name::Key;
use crate::store::{entry_from_text, entry_to_text};
use crate::world::{Entry, Identity};

/// The kind of operation.
const OPERATION: &str = "operation";

/// What stands in an intent.
#[derive(Clone, Debug, Default)]
pub struct Fields(DocumentMut);

/// Why an intent cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// It is no TOML, or no text at all.
    Damaged,
    /// This is missing or wrong.
    Missing(&'static str),
    /// Nobody here knows such an operation.
    Unknown,
}

impl NotRead {
    fn message(&self) -> Message {
        match self {
            Self::Damaged => Message::new("work.intent.damaged"),
            Self::Missing(field) => Message::new("work.intent.missing").arg(*field),
            Self::Unknown => Message::new("work.intent.unknown"),
        }
    }
}

impl Fields {
    pub(super) fn put(&mut self, name: &str, text: &str) {
        self.0[name] = Item::Value(text.into());
    }

    pub(super) fn put_numbers(&mut self, name: &str, numbers: &[f64]) {
        let numbers: Array = numbers.iter().copied().collect();
        self.0[name] = Item::Value(Value::Array(numbers));
    }

    /// A world with everything known about it, as `worlds.toml` has it.
    pub(super) fn put_entry(&mut self, name: &str, entry: &Entry) {
        self.put(name, &entry_to_text(entry));
    }

    pub(super) fn text(&self, name: &'static str) -> Result<&str, NotRead> {
        let text = self.0.get(name).and_then(Item::as_str);
        text.ok_or(NotRead::Missing(name))
    }

    pub(super) fn key(&self, name: &'static str) -> Result<Key, NotRead> {
        Key::parse(self.text(name)?).ok_or(NotRead::Missing(name))
    }

    /// `None` if there is none.
    pub(super) fn identity(&self, name: &'static str) -> Result<Option<Identity>, NotRead> {
        if !self.0.contains_key(name) {
            return Ok(None);
        }
        let identity = Identity::parse(self.text(name)?);
        identity.map(Some).ok_or(NotRead::Missing(name))
    }

    /// `None` if there are none.
    pub(super) fn numbers(&self, name: &'static str) -> Result<Option<Vec<f64>>, NotRead> {
        let Some(item) = self.0.get(name) else {
            return Ok(None);
        };
        let numbers = item.as_array().and_then(|numbers| {
            let numbers = numbers.iter().map(Value::as_float);
            numbers.collect::<Option<Vec<_>>>()
        });
        numbers.map(Some).ok_or(NotRead::Missing(name))
    }

    pub(super) fn entry(&self, name: &'static str) -> Result<Entry, NotRead> {
        entry_from_text(self.text(name)?).map_err(|_| NotRead::Missing(name))
    }
}

fn file(places: &Places, number: u64) -> PathBuf {
    places.work().join(format!("{number}.toml"))
}

/// Writes the intent of an operation. When this answers, it is on the disk, without power too.
pub(super) fn write(
    disk: &dyn Disk,
    places: &Places,
    number: u64,
    operation: &dyn Operation,
) -> io::Result<()> {
    let mut fields = Fields::default();
    fields.put(OPERATION, operation.kind().word);
    operation.write(&mut fields);
    let text = fields.0.to_string();
    folders::write(disk, &file(places, number), text.as_bytes())
}

/// Takes the intent away. Doing it twice does no harm.
pub(super) fn strike(disk: &dyn Disk, places: &Places, number: u64) -> io::Result<()> {
    match disk.remove_file(&file(places, number)) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    disk.flush(&places.work())
}

/// What an earlier run of the server has left.
#[derive(Debug, Default)]
pub struct Left {
    /// The operations to go on with, by the numbers of their intents, oldest first.
    pub operations: Vec<(u64, Box<dyn Operation>)>,
    /// What cannot be read. It is put aside, and no folder is touched because of it.
    pub problems: Vec<Problem>,
    /// The first number that is free.
    pub next: u64,
}

/// Reads all intents at the start. Touches files.
pub fn left(disk: &dyn Disk, places: &Places) -> Left {
    let mut left = Left {
        next: 1,
        ..Left::default()
    };
    let folder = places.work();
    // Numbers of those put aside are not used again, so that none is replaced.
    let mut take = |name: &str| {
        let own = number(name, ".toml");
        let used = own.or_else(|| number(name, ".damaged"));
        left.next = left.next.max(used.map_or(1, |used| used.saturating_add(1)));
        own
    };
    let mut problems = Vec::new();
    let mut numbers = Vec::new();
    match disk.names(&folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => problems.push(problem(&folder, &error)),
        Ok(names) => {
            for name in names {
                match name {
                    Err(error) => problems.push(problem(&folder, &error)),
                    Ok(name) => {
                        let text = name.to_string_lossy();
                        if number(&text, ".toml.part").is_some() {
                            // Cut off while it was written, so nothing had begun. The next one with
                            // this number would replace it as well.
                            let _ = disk.remove_file(&folder.join(&name));
                        }
                        numbers.extend(take(&text));
                    }
                }
            }
        }
    }
    left.problems = problems;
    numbers.sort_unstable();
    for number in numbers {
        let path = file(places, number);
        match disk.read(&path) {
            // It may be better at the next start, so it stays.
            Err(error) => left.problems.push(problem(&path, &error)),
            Ok(text) => match read(&text) {
                Ok(operation) => left.operations.push((number, operation)),
                Err(why) => {
                    let name = path.display().to_string();
                    left.problems.push(Problem::of(name, why.message()));
                    left.problems.extend(put_aside(disk, &path));
                }
            },
        }
    }
    left
}

fn problem(path: &Path, error: &io::Error) -> Problem {
    Problem::failed(path.display().to_string(), error)
}

/// The number in a name such as `17.toml`.
fn number(name: &str, end: &str) -> Option<u64> {
    let number = name.strip_suffix(end)?;
    let is_number = number.bytes().all(|b| b.is_ascii_digit());
    is_number.then(|| number.parse().ok()).flatten()
}

fn read(text: &[u8]) -> Result<Box<dyn Operation>, NotRead> {
    let text = str::from_utf8(text).map_err(|_| NotRead::Damaged)?;
    let fields = Fields(text.parse().map_err(|_| NotRead::Damaged)?);
    let word = fields.text(OPERATION)?;
    let kind = KINDS.iter().find(|kind| kind.word == word);
    let read = kind.and_then(|kind| kind.read).ok_or(NotRead::Unknown)?;
    read(&fields)
}

fn put_aside(disk: &dyn Disk, path: &Path) -> Option<Problem> {
    let to = path.with_extension("damaged");
    let done = disk.rename(path, &to).and_then(|()| {
        let folder = path.parent().unwrap_or(path);
        disk.flush(folder)
    });
    done.err().map(|error| problem(path, &error))
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Tree;

    use super::super::{Create, Spawn};
    use super::*;
    use crate::name::new_world;
    use crate::world::Environment;

    fn places() -> Places {
        Places {
            server: "".into(),
            level: "world".into(),
            own: "plugins/soulworlds".into(),
        }
    }

    #[test]
    fn an_intent_comes_back_with_everything() {
        let (name, key) = new_world("sky:Arena").unwrap();
        let mut entry = Entry::new(name, key, Environment::Nether);
        entry.properties.play.pvp = false;
        entry.meta.set("a", "b \"\"\" \\ \n c").unwrap();
        let spawn = Spawn {
            at: [0.5, -64.0, 1e6],
            pitch: -30.5,
            yaw: 0.1,
        };
        let create = Create::new(entry, i64::MIN).spawn(Some(spawn));
        let tree = Tree::new();
        write(&tree, &places(), 7, &create).unwrap();
        let left = left(&tree, &places());
        assert!(left.problems.is_empty() && left.next == 8);
        let [(7, read)] = &left.operations[..] else {
            panic!("{left:?}");
        };
        assert_eq!(format!("{read:?}"), format!("{create:?}"));
        strike(&tree, &places(), 7).unwrap();
        strike(&tree, &places(), 7).unwrap();
        assert!(tree.below(places().work()).is_empty());
    }

    #[test]
    fn what_cannot_be_read_is_put_aside_and_named() {
        let tree = Tree::new()
            .file("plugins/soulworlds/work/2.toml", "operation = \"cre")
            .file("plugins/soulworlds/work/3.toml", "operation = \"explode\"")
            .file("plugins/soulworlds/work/4.toml", "operation = \"create\"")
            .file("plugins/soulworlds/work/5.toml", [0xff])
            .file("plugins/soulworlds/work/9.toml.part", "")
            .file("plugins/soulworlds/work/other.toml", "")
            .folder("world/dimensions/minecraft/arena");
        let left = left(&tree, &places());
        assert!(left.operations.is_empty());
        assert_eq!((left.problems.len(), left.next), (4, 6));
        assert!(tree.has("plugins/soulworlds/work/2.damaged"));
        assert!(!tree.has("plugins/soulworlds/work/2.toml"));
        assert!(!tree.has("plugins/soulworlds/work/9.toml.part"));
        assert!(tree.has("world/dimensions/minecraft/arena"));
        assert_eq!(super::left(&tree, &places()).next, 6);
    }
}
