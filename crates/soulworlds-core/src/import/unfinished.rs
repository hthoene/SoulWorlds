//! An import of players that has begun. It stands in a file until every player is done, so that the
//! next start goes on with it.

use std::path::PathBuf;

use soulkit::message::Message;
use toml_edit::{DocumentMut, value};

use crate::carried::Import;
use crate::fields::NotRead;
use crate::name::Key;

const HEAD: &str = "\
# SoulWorlds is taking over players and goes on with it at the next start.
";
const NUMBER: &str = "number";
const FOLDER: &str = "folder";
const WORLD: &str = "world";
const REPLACES: &str = "replaces";

/// What was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfinished {
    /// Which import it is: the seconds since 1970 it has begun at.
    pub number: u64,
    /// The folder it reads.
    pub folder: PathBuf,
    /// The world its files of players belong to; `None` if it is the folder of the original.
    pub world: Option<Key>,
    /// Whether sets that are there give way.
    pub replaces: bool,
}

impl Unfinished {
    /// Reads the file, or says why it cannot be read.
    pub fn read(text: &str) -> Result<Self, Message> {
        let read = || {
            let file: DocumentMut = text.parse().ok()?;
            let world = file.get(WORLD).map(|world| Key::parse(world.as_str()?));
            Some(Self {
                number: file.get(NUMBER)?.as_integer()?.try_into().ok()?,
                folder: file.get(FOLDER)?.as_str()?.into(),
                world: match world {
                    Some(world) => Some(world?),
                    None => None,
                },
                replaces: file.get(REPLACES)?.as_bool()?,
            })
        };
        read().ok_or_else(|| NotRead::Damaged.message())
    }

    /// As it stands in the file.
    pub fn to_text(&self) -> String {
        let mut file = DocumentMut::new();
        file.decor_mut().set_prefix(HEAD);
        file[NUMBER] = value(i64::try_from(self.number).unwrap_or(i64::MAX));
        file[FOLDER] = value(self.folder.display().to_string());
        if let Some(world) = &self.world {
            file[WORLD] = value(world.as_str());
        }
        file[REPLACES] = value(self.replaces);
        file.to_string()
    }

    /// As the records of players remember it. Each world is a source of its own.
    pub fn import(&self, identity: Option<crate::world::Identity>) -> Import {
        Import {
            number: self.number,
            source: identity.map_or(0, |identity| identity.0),
            replaces: self.replaces,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_back_as_it_was() {
        let one = Unfinished {
            number: 1_766_000_000,
            folder: "plugins/a \"b\"".into(),
            world: Key::parse("arena"),
            replaces: true,
        };
        assert_eq!(Unfinished::read(&one.to_text()).unwrap(), one);
        let other = Unfinished { world: None, ..one };
        assert_eq!(Unfinished::read(&other.to_text()).unwrap(), other);
        assert!(Unfinished::read("number = 5").is_err());
        assert!(Unfinished::read("number").is_err());
    }
}
