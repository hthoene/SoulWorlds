//! The places a world's folder can be in, and what is put into one or left out of a copy.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use soulkit::folders::{self, Found, Work};
use soulkit::message::Message;

use super::nbt::Tag;
use super::place::{IDENTITY, Place, Places, SETTINGS, SIGNS, UNFINISHED, failed};
use super::{Around, Loaded, Spawn};
use crate::name::Key;
use crate::world::Identity;

/// The game rules of a world, below its folder.
pub(super) const RULES: &str = "data/minecraft/game_rules.dat";
/// Its border.
pub(super) const BORDER: &str = "data/minecraft/world_border.dat";
/// Where the spawn stands: as the server writes it now, and as every world has it.
const SPAWN: [(&str, &str); 2] = [
    ("data/paper/level_overrides.dat", "data"),
    ("level.dat", "Data"),
];
/// What no copy of a world gets, since the server has to write it anew.
const OWN: [&str; 2] = ["session.lock", UNFINISHED];
/// The folders of a world in which no other world lies.
const INNER: [&str; 5] = ["region", "entities", "poi", "data", "dimensions"];
/// Folders in folders when another world is looked for.
const DEEPEST: usize = 8;
/// The next name for a folder that is to go.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// A place where a world's folder is, or is about to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Where the server looks for the world: among the dimensions of the main one, or in a folder of
    /// its own beside it, as older servers did.
    Home {
        /// The world.
        key: Key,
        /// Whether it has a folder of its own.
        is_own: bool,
    },
    /// The same, wherever of the two the world lies now.
    There(Key),
    /// Where a kept world lies.
    Kept(u64),
    /// Everything of a kept world.
    Record(u64),
    /// Where a copy lies until it is whole. The key is that of the new world.
    Copy(Key),
    /// Where folders wait that nobody needs any more. Each gets a name of its own.
    Going,
}

impl Places {
    /// Where a world would lie; `None` if its key allows no folder of its own.
    pub(super) fn home(&self, key: &Key, is_own: bool) -> Option<PathBuf> {
        let (dimension, own) = self.of(key);
        if is_own { own } else { Some(dimension) }
    }

    pub(super) fn deleted(&self) -> PathBuf {
        self.own.join("deleted")
    }

    /// The path of a place. Of [`Spot::Going`] it is what all names there begin with.
    pub(super) fn spot(&self, spot: &Spot) -> PathBuf {
        let record = |number: &u64| self.deleted().join(number.to_string());
        match spot {
            Spot::Home { key, is_own } => {
                let home = self.home(key, *is_own);
                home.unwrap_or_else(|| self.of(key).0)
            }
            Spot::There(key) => self.of(key).0,
            Spot::Kept(number) => record(number).join("world"),
            Spot::Record(number) => record(number),
            Spot::Copy(key) => {
                let name = key.as_str().replace(':', "+").replace('/', ",");
                self.work().join(format!("copy-{name}"))
            }
            Spot::Going => self.work().join("going-"),
        }
    }
}

impl Around<'_> {
    /// Whether a world lies in a folder of its own beside the main one.
    pub(super) fn is_own(&self, key: &Key, place: &Path) -> bool {
        self.places.home(key, true).is_some_and(|own| own == place)
    }

    /// A name for a folder that is to go. Nothing lies there, and nobody else gets it.
    pub(super) fn free_going(&self) -> io::Result<PathBuf> {
        let start = self.places.spot(&Spot::Going).into_os_string();
        loop {
            // Several operations may ask before the first of them has put a folder there.
            let mut path = start.clone();
            path.push(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
            if self.disk.look(path.as_ref())?.is_none() {
                return Ok(path.into());
            }
        }
    }

    /// The bytes of a folder.
    pub(super) fn measure(&self, folder: &Path) -> Result<u64, Message> {
        let size = Work::size(folder).run(self.disk);
        size.map(|size| size.bytes)
            .map_err(|why| Message::text(why.to_string()))
    }

    /// The bytes of a world, wherever it lies, and whether that is all: it stops when `is_late` says so.
    pub fn weigh(&self, key: &Key, is_late: &dyn Fn() -> bool) -> (u64, bool) {
        let Ok(Place::World { path, .. } | Place::Unfinished(path)) = self.look(key) else {
            return (0, true);
        };
        let mut work = Work::size(&path);
        loop {
            match work.go_on(self.disk) {
                Ok(Some(_)) if !is_late() => {}
                // What cannot be read is missing.
                done => return (work.done().bytes, matches!(done, Ok(None))),
            }
        }
    }

    /// The folders that can hold `data/` of a world: that of its dimension first.
    fn data_folders(key: &Key, folder: &Path) -> [PathBuf; 2] {
        let inner = folder
            .join("dimensions")
            .join(key.namespace())
            .join(key.path());
        [inner, folder.to_owned()]
    }

    /// The content of a small file of a world, wherever it lies in it.
    fn file_of(&self, key: &Key, folder: &Path, name: &str) -> Option<Vec<u8>> {
        let places = Self::data_folders(key, folder);
        places
            .iter()
            .find_map(|place| self.small(&place.join(name)))
    }

    /// The seed a world was made with.
    pub(super) fn seed_of(&self, key: &Key, folder: &Path) -> Option<i64> {
        let settings = Tag::read(&self.file_of(key, folder, SETTINGS)?)?;
        match settings.at(&["data", "seed"])? {
            Tag::Number(seed) => Some(*seed),
            _ => None,
        }
    }

    /// The spawn of a world, as it stands in its folder.
    pub(super) fn spawn_of(&self, key: &Key, folder: &Path) -> Option<Spawn> {
        SPAWN.iter().find_map(|(file, data)| {
            let file = Tag::read(&self.file_of(key, folder, file)?)?;
            let spawn = file.at(&[data, "spawn"])?;
            let Tag::Numbers(at) = spawn.at(&["pos"])? else {
                return None;
            };
            let angle = |name| match spawn.at(&[name]) {
                Some(Tag::Angle(angle)) => *angle,
                _ => 0.0,
            };
            let [x, y, z] = <[i32; 3]>::try_from(at.as_slice()).ok()?.map(f64::from);
            Some(Spawn {
                at: [x, y, z],
                pitch: angle("pitch"),
                yaw: angle("yaw"),
            })
        })
    }

    /// Puts an identity and some small files of another world into the folder of one that is still to be
    /// made, or that has lost its identity.
    pub(super) fn equip(
        &self,
        folder: &Path,
        identity: Option<Identity>,
        key: &Key,
        from: Option<&Path>,
        files: &[&str],
    ) -> io::Result<()> {
        for name in files {
            if let Some(content) = from.and_then(|from| self.file_of(key, from, name)) {
                folders::write(self.disk, &folder.join(name), &content)?;
            }
        }
        if let Some(Identity(number)) = identity {
            // The server reads this one of the two if the other is missing.
            folders::write(self.disk, &folder.join(IDENTITY[1]), &number.to_be_bytes())?;
        }
        Ok(())
    }

    /// Takes these files out of a copy the server has made and gives it this identity.
    pub(super) fn adopt(
        &self,
        folder: &Path,
        identity: Option<Identity>,
        without: &[&str],
    ) -> io::Result<()> {
        for name in without {
            let file = folder.join(name);
            if self.disk.look(&file)?.is_some() {
                self.disk.remove_file(&file)?;
                self.disk.flush(file.parent().unwrap_or(folder))?;
            }
        }
        identity.map_or(Ok(()), |identity| self.number(folder, identity))
    }

    /// What a copy of a world leaves out, with these files besides.
    pub(super) fn left_out(key: &Key, folder: &Path, more: &[&str]) -> Vec<PathBuf> {
        let names = || IDENTITY.iter().chain(&OWN).chain(more);
        let folders = Self::data_folders(key, folder);
        let all = folders.iter().flat_map(|own| {
            let below = own.strip_prefix(folder).unwrap_or(own);
            names().map(|name| below.join(name))
        });
        all.collect()
    }

    /// Refuses a folder that would take another world along.
    pub(super) fn expect_alone(&self, folder: &Path) -> Result<(), Message> {
        match self.other_world(folder, 0).map_err(failed(folder))? {
            None => Ok(()),
            Some(other) => {
                let other = Message::text(other.display().to_string());
                Err(Message::new("work.folder.two").arg(other))
            }
        }
    }

    fn other_world(&self, folder: &Path, depth: usize) -> io::Result<Option<PathBuf>> {
        for name in self.disk.names(folder)? {
            let name = name?;
            let inner = folder.join(&name);
            let is_folder = matches!(self.disk.look(&inner)?, Some(Found::Folder { .. }));
            if !is_folder || INNER.iter().any(|own| name == *own) {
                continue;
            }
            for sign in SIGNS {
                if self.disk.look(&inner.join(sign))?.is_some() {
                    return Ok(Some(inner));
                }
            }
            if depth < DEEPEST
                && let Some(other) = self.other_world(&inner, depth + 1)?
            {
                return Ok(Some(other));
            }
        }
        Ok(None)
    }

    /// Refuses the place of a new world if something is there.
    pub(super) fn expect_empty(&self, key: &Key, name: &str) -> Result<(), Message> {
        if self.server.find(key) != Loaded::Gone {
            return Err(Message::new("work.create.exists").arg(Message::text(name)));
        }
        match self.look(key)? {
            // The server could not finish what is there, so nobody has built in it, and it begins anew.
            Place::Empty | Place::Unfinished(_) => Ok(()),
            Place::Other(path) | Place::World { path, .. } => {
                let path = Message::text(path.display().to_string());
                Err(Message::new("work.create.folder").arg(path))
            }
        }
    }

    /// The folder of a known world that is about to be moved, or why it cannot be.
    pub(super) fn movable(
        &self,
        key: &Key,
        name: &str,
    ) -> Result<(PathBuf, Option<Identity>), Message> {
        let (path, identity) = match self.look(key)? {
            Place::World { path, identity } => (path, identity),
            // The server has begun it, and nobody has built there.
            Place::Unfinished(path) => (path, None),
            Place::Other(path) => {
                let path = Message::text(path.display().to_string());
                return Err(Message::new("work.folder.no-world").arg(path));
            }
            Place::Empty => return Err(vanished(name)),
        };
        self.expect_alone(&path)?;
        Ok((path, identity))
    }
}

/// What to say about a world whose folder is missing.
pub(super) fn vanished(name: &str) -> Message {
    Message::new("work.folder.vanished").arg(Message::text(name))
}
