//! Where worlds lie, and what lies there.

use std::io;
use std::path::{Path, PathBuf};

use soulkit::folders::{self, Found};
use soulkit::message::Message;

use super::nbt::Tag;
use super::run::Around;
use crate::name::Key;
use crate::world::{Entry, Environment, Identity};

/// The server writes it before anything else of a new world, and deletes it when all is there.
pub(super) const UNFINISHED: &str = "soulshale-unfinished-world";
/// One of these is there if a world is.
pub(super) const SIGNS: [&str; 3] = ["level.dat", SETTINGS, "region"];
/// Seed and generator.
pub(super) const SETTINGS: &str = "data/minecraft/world_gen_settings.dat";
/// The identity, as the server writes it now and as older ones did.
pub(super) const IDENTITY: [&str; 2] = ["data/paper/metadata.dat", "uid.dat"];
/// Larger ones are not what they are called.
const LARGEST: u64 = 16 << 20;

/// The folders everything lies in.
#[derive(Clone, Debug)]
pub struct Places {
    /// The server's own folder.
    pub server: PathBuf,
    /// That of the main world.
    pub level: PathBuf,
    /// SoulWorlds' own.
    pub own: PathBuf,
}

/// What lies in the place of a world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// Nothing.
    #[default]
    Empty,
    /// Something that is no world.
    Other(PathBuf),
    /// A world the server has begun to make.
    Unfinished(PathBuf),
    /// A world.
    World {
        /// Its folder.
        path: PathBuf,
        /// The identity in it.
        identity: Option<Identity>,
    },
}

/// What the files of a world say about it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The identity in it.
    pub identity: Option<Identity>,
    /// Its seed.
    pub seed: Option<i64>,
    /// The kinds of its dimensions; empty if nobody can tell.
    pub kinds: Vec<Environment>,
}

impl Places {
    /// Where the server looks for a world: among the dimensions of the main world, where it makes
    /// new ones, and in a folder of its own, as older servers did.
    pub(super) fn of(&self, key: &Key) -> (PathBuf, Option<PathBuf>) {
        let dimensions = self.level.join("dimensions").join(key.namespace());
        let has_own = key.namespace() == "minecraft" && !key.path().contains('/');
        let own = has_own.then(|| self.server.join(key.path()));
        (dimensions.join(key.path()), own)
    }

    /// SoulWorlds' folder for unfinished work.
    pub(super) fn work(&self) -> PathBuf {
        self.own.join("work")
    }
}

impl Around<'_> {
    /// What lies in the place of a world, or why nobody can tell. Touches files.
    pub(super) fn look(&self, key: &Key) -> Result<Place, Message> {
        let (dimension, own) = self.places.of(key);
        let there = self.look_at(&dimension)?;
        // Other folders of the server are called as they like.
        if there == Place::Empty
            && let Some(own) = own
            && let old @ (Place::World { .. } | Place::Unfinished(_)) = self.look_at(&own)?
        {
            return Ok(old);
        }
        Ok(there)
    }

    /// The folder of a world; `None` if there is none. Touches files.
    pub fn folder(&self, key: &Key) -> Option<PathBuf> {
        match self.look(key).ok()? {
            place @ Place::World { .. } => Some(place.path().to_owned()),
            _ => None,
        }
    }

    pub(super) fn look_at(&self, path: &Path) -> Result<Place, Message> {
        let found = self.disk.look(path).map_err(failed(path))?;
        let is_folder = matches!(found, Some(Found::Folder { .. }));
        if found.is_none() || is_folder && self.is_empty(path).map_err(failed(path))? {
            return Ok(Place::Empty);
        }
        let has = |name: &str| {
            let there = self.disk.look(&path.join(name));
            there.map(|there| there.is_some()).map_err(failed(path))
        };
        if !is_folder {
            return Ok(Place::Other(path.to_owned()));
        }
        if has(UNFINISHED)? {
            return Ok(Place::Unfinished(path.to_owned()));
        }
        for sign in SIGNS {
            if has(sign)? {
                return Ok(Place::World {
                    path: path.to_owned(),
                    identity: self.identity(path),
                });
            }
        }
        Ok(Place::Other(path.to_owned()))
    }

    /// What the files of a world say, or why there is none. `name` is what it was called. Touches files.
    pub fn facts(&self, key: &Key, name: &str) -> Result<Facts, Message> {
        let place = self.look(key)?;
        let Place::World { path, identity } = &place else {
            let entry = Entry::new(name, key.clone(), Environment::Normal);
            return Err(self.no_world(&entry, &place));
        };
        let settings = self.small(&path.join(SETTINGS));
        let settings = settings.and_then(|file| Tag::read(&file));
        let seed = settings.and_then(|settings| match settings.at(&["data", "seed"])? {
            Tag::Number(seed) => Some(*seed),
            _ => None,
        });
        Ok(Facts {
            identity: *identity,
            seed,
            kinds: self.kinds(path).unwrap_or_default(),
        })
    }

    fn is_empty(&self, folder: &Path) -> io::Result<bool> {
        match self.disk.names(folder)?.next() {
            None => Ok(true),
            Some(name) => name.map(|_| false),
        }
    }

    /// The content of a small file; `None` if there is none that can be read.
    pub(super) fn small(&self, file: &Path) -> Option<Vec<u8>> {
        match self.disk.look(file) {
            Ok(Some(Found::File { bytes: ..=LARGEST })) => self.disk.read(file).ok(),
            _ => None,
        }
    }

    fn identity(&self, folder: &Path) -> Option<Identity> {
        let [now, old] = IDENTITY.map(|name| self.small(&folder.join(name)));
        let now = now.and_then(|file| match Tag::read(&file)?.at(&["data", "uuid"])? {
            Tag::Numbers(numbers) if numbers.len() == 4 => {
                let add = |all: u128, part: &i32| all << 32 | u128::from(part.cast_unsigned());
                Some(Identity(numbers.iter().fold(0, add)))
            }
            _ => None,
        });
        now.or_else(|| Some(Identity(u128::from_be_bytes(old?.try_into().ok()?))))
    }

    /// Gives the world in a folder a new identity. Without one the server makes it from the name of
    /// the world if no Soulshale newer than beta.40 has loaded it, and then all that ever had this name
    /// would be the same one.
    pub(super) fn renumber(&self, folder: &Path) -> io::Result<()> {
        self.number(folder, self.server.draw())
    }

    /// Gives the world in a folder this identity.
    pub(super) fn number(&self, folder: &Path, identity: Identity) -> io::Result<()> {
        let [now, old] = IDENTITY.map(|name| folder.join(name));
        // As long as the other file is there, that one counts, and this is done again after a crash.
        let Identity(number) = identity;
        folders::write(self.disk, &old, &number.to_be_bytes())?;
        if self.disk.look(&now)?.is_some() {
            self.disk.remove_file(&now)?;
            self.disk.flush(now.parent().unwrap_or(folder))?;
        }
        Ok(())
    }

    /// Refuses a folder that surely holds another kind of world.
    pub(super) fn expect_kind(&self, entry: &Entry) -> Result<(), Message> {
        let Place::World { path: folder, .. } = self.look(&entry.key)? else {
            return Ok(());
        };
        let kinds = self.kinds(&folder).unwrap_or_default();
        let Some(&found) = kinds.first() else {
            return Ok(());
        };
        if kinds.contains(&entry.environment) {
            return Ok(());
        }
        let wrong = Message::new("work.folder.kind").arg(entry.environment.word());
        Err(wrong.arg(found.word()))
    }

    /// The kinds of the dimensions in a folder; empty if one is of a kind the game does not have.
    pub(super) fn kinds(&self, folder: &Path) -> Option<Vec<Environment>> {
        let settings = Tag::read(&self.small(&folder.join(SETTINGS))?)?;
        let dimensions = settings.at(&["data", "dimensions"])?.entries().iter();
        let kind = |(_, dimension): &(String, Tag)| match dimension.at(&["type"])? {
            Tag::Text(kind) => match kind.as_str() {
                "minecraft:overworld" | "minecraft:overworld_caves" => Some(Environment::Normal),
                "minecraft:the_nether" => Some(Environment::Nether),
                "minecraft:the_end" => Some(Environment::End),
                _ => None,
            },
            _ => None,
        };
        dimensions.map(kind).collect()
    }

    /// Why a world cannot be opened that does not lie in its place, and what helps.
    pub(super) fn no_world(&self, entry: &Entry, place: &Place) -> Message {
        if let Place::Other(path) = place {
            let path = Message::text(path.display().to_string());
            return Message::new("work.folder.no-world").arg(path);
        }
        // Capitals in a downloaded one are the most likely reason.
        let typed = self.places.server.join(&*entry.name);
        let is_typed = *entry.name != *entry.key.path()
            && matches!(self.look_at(&typed), Ok(Place::World { .. }));
        let text = |path: &Path| Message::text(path.display().to_string());
        if is_typed {
            let hint = Message::new("work.folder.capitals").arg(text(&typed));
            return hint.arg(entry.key.path());
        }
        Message::new("work.folder.missing").arg(text(&self.places.of(&entry.key).0))
    }
}

/// What to say when the disk refuses.
pub(super) fn failed(path: &Path) -> impl Fn(io::Error) -> Message {
    move |error| {
        let failed = Message::new("work.disk").arg(Message::text(path.display().to_string()));
        failed.arg(Message::text(error.to_string()))
    }
}

impl Place {
    /// Its folder; empty if there is none.
    pub(super) fn path(&self) -> &Path {
        match self {
            Self::Empty => Path::new(""),
            Self::Other(path) | Self::Unfinished(path) | Self::World { path, .. } => path,
        }
    }
}
