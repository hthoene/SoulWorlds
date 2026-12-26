//! Groups of worlds that share what a player carries, and whose set belongs into which world.
//!
//! What a group shares is the same in all its worlds. Everything else each world has for itself, and a
//! world without a group has all for itself.

mod moved;
mod share;
mod wants;

pub use moved::{Copies, left};
pub use share::{Share, Shares};
pub use wants::{Conflict, Mode, Owner, Wants, Whose, conflicts, wants};

use regex_lite::{Regex, RegexBuilder};
use soulkit::message::Message;

use crate::name::{Key, fits};
use crate::named::{All, Named};

/// The file with all of them.
pub const FILE: &str = "groups.toml";
/// The group that is there from the start, with the main world, its Nether and its End.
pub const DEFAULT: &str = "default";
/// The longest text for worlds, in characters, and the bytes its regular expression may take.
const LONGEST: usize = 200;
const LARGEST: usize = 1 << 16;
/// What stands in front of a regular expression.
const REGEX: &str = "r=";

/// A group.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    name: Box<str>,
    /// Which one it is. Sets of players belong to the number, so the name can change.
    pub number: u64,
    /// Its worlds.
    pub worlds: Vec<Worlds>,
    /// What is the same in all of them.
    pub shares: Shares,
    /// What nobody touches in its worlds: players keep what they come with.
    pub disabled: Shares,
}

/// All of them.
pub type Groups = All<Group>;

impl Named for Group {
    fn name(&self) -> &str {
        &self.name
    }
}

/// Worlds as they are typed: a name, a pattern with `*`, or `r=` and a regular expression.
#[derive(Clone, Debug)]
pub struct Worlds {
    text: Box<str>,
    regex: Option<Regex>,
}

impl PartialEq for Worlds {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Group {
    /// One without worlds that shares nothing. Its number comes from the name, so one that is made again
    /// is the same.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            number: number_of(name),
            worlds: Vec::new(),
            shares: Shares::NONE,
            disabled: Shares::NONE,
        }
    }

    /// The one that is there from the start.
    pub fn first() -> Self {
        let own = ["overworld", "the_nether", "the_end"];
        let worlds = own.iter().filter_map(|name| Worlds::read(name).ok());
        Self {
            worlds: worlds.collect(),
            shares: Shares::ALL,
            ..Self::new(DEFAULT)
        }
    }

    /// Whether a world is in it. `name` is what operators call it.
    pub fn has(&self, name: &str, key: &Key) -> bool {
        self.worlds.iter().any(|worlds| worlds.has(name, key))
    }
}

impl Groups {
    /// The numbers of those that name this world, not those with a pattern it fits.
    pub(crate) fn naming(&self, name: &str, key: &Key) -> impl Iterator<Item = u64> {
        let all = self.all().iter();
        let own = all.filter(|group| group.worlds.iter().any(|one| one.names(name, key)));
        own.map(|group| group.number)
    }

    /// Takes a world out of those that name it.
    pub(crate) fn leave(&mut self, name: &str, key: &Key) {
        let numbers: Vec<_> = self.naming(name, key).collect();
        self.each(&numbers, |group| {
            group.worlds.retain(|worlds| !worlds.names(name, key));
        });
    }

    /// Puts a world into those with these numbers that do not have it.
    pub(crate) fn join(&mut self, numbers: &[u64], name: &str, key: &Key) {
        let Ok(worlds) = Worlds::read(name) else {
            return;
        };
        self.each(numbers, |group| {
            if !group.has(name, key) {
                group.worlds.push(worlds.clone());
            }
        });
    }

    fn each(&mut self, numbers: &[u64], edit: impl Fn(&mut Group)) {
        let own = self.all().iter();
        let own = own.filter(|group| numbers.contains(&group.number));
        for mut group in own.map(|group| Group::clone(group)).collect::<Vec<_>>() {
            edit(&mut group);
            self.set(group);
        }
    }
}

/// The number of a group with this name, in any case (FNV-1a).
fn number_of(name: &str) -> u64 {
    let name = name.to_lowercase();
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |number, byte| {
        (number ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl Worlds {
    /// Reads them.
    pub fn read(text: &str) -> Result<Self, Message> {
        let text = text.trim();
        let wrong = || Message::new("group.worlds").arg(text);
        if text.is_empty() || text.chars().count() > LONGEST {
            return Err(wrong());
        }
        let regex = text.strip_prefix(REGEX).map(|inner| {
            // It has to fit the whole name.
            let mut regex = RegexBuilder::new(&format!("^(?:{inner})$"));
            regex.case_insensitive(true).size_limit(LARGEST).build()
        });
        Ok(Self {
            text: text.into(),
            regex: regex.transpose().map_err(|_| wrong())?,
        })
    }

    /// As they were typed.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether they name one world and no other.
    pub fn is_one(&self) -> bool {
        self.regex.is_none() && !self.text.contains('*')
    }

    /// Whether this world is meant, and no other.
    fn names(&self, name: &str, key: &Key) -> bool {
        self.is_one() && self.has(name, key)
    }

    /// Whether this world is meant.
    pub fn has(&self, name: &str, key: &Key) -> bool {
        let names = [name, key.short(), key.as_str()];
        names.iter().any(|name| match &self.regex {
            Some(regex) => regex.is_match(name),
            None => fits(&self.text, name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_are_named_by_name_pattern_or_expression() {
        let key = |text: &str| Key::parse(text).unwrap();
        for (text, name, is_meant) in [
            ("Arena", "arena", true),
            ("arena_*", "arena_7", true),
            ("arena_*", "arena", false),
            ("r=world_[0-9]_player", "world_1_player", true),
            ("r=world_[0-9]_player", "world_x_player", false),
            ("r=world", "my_world", false),
            ("r=a|b", "ab", false),
        ] {
            let worlds = Worlds::read(text).unwrap();
            assert_eq!(worlds.has(name, &key(name)), is_meant, "{text} {name}");
        }
        assert!(
            Worlds::read("sky:odd")
                .unwrap()
                .has("sky_odd", &key("sky:odd"))
        );
        assert!(Worlds::read("r=(").is_err() && Worlds::read(" ").is_err());
        assert!(Worlds::read(&"a".repeat(300)).is_err());
    }

    #[test]
    fn a_group_made_again_is_the_same_one() {
        assert_eq!(Group::new("Lobby").number, Group::new("lobby").number);
        assert_ne!(Group::new("lobby").number, Group::new("lobbz").number);
    }
}
