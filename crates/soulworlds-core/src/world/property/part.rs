//! Everything an operator can change about a world under one kind of name: its own properties and
//! those each kind of beings has.

use std::fmt;

use soulkit::config::Shape;
use soulkit::message::Message;

use super::{Beings, Choice, Form, Properties, Property, Spawn, all, find};

/// What stands before the kind of beings in a name.
const SPAWNING: &str = "spawning";

/// A property of a world, such as `pvp` or `spawning.monster.spawn`.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    /// One of the world itself.
    Own(&'static Property<Properties>),
    /// One of a kind of beings.
    Of(Beings, &'static Property<Spawn>),
}

/// Does the same with whatever type the property has.
macro_rules! either {
    ($part:expr, $property:ident => $does:expr) => {
        match $part {
            Part::Own($property) => $does,
            Part::Of(_, $property) => $does,
        }
    };
}

impl Part {
    /// All of them, in the order of the documentation.
    pub fn all() -> impl Iterator<Item = Self> {
        let spawning = Beings::ALL.into_iter().flat_map(|(_, beings)| {
            let all = Spawn::PROPERTIES.iter();
            all.map(move |property| Self::Of(beings, property))
        });
        all().map(Self::Own).chain(spawning)
    }

    /// The one with this name.
    pub fn find(name: &str) -> Option<Self> {
        let Some((group, rest)) = name.split_once('.') else {
            return find(name).map(Self::Own);
        };
        let (beings, name) = rest.split_once('.').filter(|_| group == SPAWNING)?;
        let mut all = Spawn::PROPERTIES.iter();
        let property = all.find(|property| property.is_called(name))?;
        Some(Self::Of(Beings::parse(beings)?, property))
    }

    /// Its name in commands and files, without that of the kind of beings.
    pub fn short(self) -> String {
        either!(self, property => property.name())
    }

    /// What it does.
    pub fn about(self) -> &'static str {
        either!(self, property => property.about)
    }

    /// What it may be. [`Self::set`] has the last word.
    pub fn shape(self) -> Shape {
        either!(self, property => property.shape())
    }

    /// Whether it is a list, whose values stand with commas between them.
    pub fn is_list(self) -> bool {
        either!(self, property => property.form == Form::List)
    }

    /// What may be typed for it, or for one value of a list.
    pub fn choices(self) -> Vec<Choice> {
        either!(self, property => property.choices())
    }

    /// The value that means "none" or "as the server says" and need not fit the shape.
    pub fn none(self) -> Option<&'static str> {
        either!(self, property => property.none())
    }

    /// Its value in a world.
    pub fn get(self, of: &Properties) -> String {
        match self {
            Self::Own(property) => property.get(of),
            Self::Of(beings, property) => property.get(&of.spawning[beings]),
        }
    }

    /// Whether it is what it is as long as nobody changes it.
    pub fn is_default(self, of: &Properties) -> bool {
        match self {
            Self::Own(property) => property.is_default(of),
            Self::Of(beings, property) => property.is_default(&of.spawning[beings]),
        }
    }

    /// Sets it, or back to its default without a value. Says what it must be and changes nothing if
    /// the value is wrong.
    pub fn set(self, of: &mut Properties, value: Option<&str>) -> Result<(), Message> {
        match (self, value) {
            (Self::Own(property), Some(value)) => property.set(of, value),
            (Self::Own(property), None) => {
                property.reset(of);
                Ok(())
            }
            (Self::Of(beings, property), Some(value)) => {
                property.set(&mut of.spawning[beings], value)
            }
            (Self::Of(beings, property), None) => {
                property.reset(&mut of.spawning[beings]);
                Ok(())
            }
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Of(beings, _) = self {
            write!(f, "{SPAWNING}.{}.", beings.word())?;
        }
        f.write_str(&self.short())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_found_by_its_name_and_goes_back() {
        for part in Part::all() {
            let name = part.to_string();
            assert_eq!(Part::find(&name).unwrap().to_string(), name);
            let mut of = Properties::default();
            assert!(part.is_default(&of));
            part.set(&mut of, Some(&part.get(&Properties::default())))
                .unwrap();
            part.set(&mut of, None).unwrap();
            assert_eq!(of, Properties::default());
        }
        let part = Part::find("spawning.monster.spawn").unwrap();
        let mut of = Properties::default();
        part.set(&mut of, Some("false")).unwrap();
        assert!(!of.spawning[Beings::Monster].spawn && !part.is_default(&of));
        for name in [
            "monster.spawn",
            "spawning.monster",
            "spawning.dragon.spawn",
            "",
        ] {
            assert!(Part::find(name).is_none(), "{name}");
        }
    }
}
