//! Worlds and what holds in them, as `worlds.toml` keeps it.

mod meta;
pub mod property;

use std::fmt;

pub use meta::{Meta, NotMeta};
use property::Properties;

use crate::name::Key;

/// What SoulWorlds knows about a world, whether it is loaded or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// What the server knows it by. Never changes.
    pub key: Key,
    /// What it is called, with its capitals.
    pub name: Box<str>,
    /// The number the server gave it when it was made, as it was seen last. `None`: the world has
    /// not been open since SoulWorlds knows it.
    pub identity: Option<Identity>,
    /// When it was made, in seconds since 1970. `None` if SoulWorlds has not made it.
    pub made: Option<u64>,
    /// What kind of world it is.
    pub environment: Environment,
    /// Its generator as `create` takes it; empty for the game's own.
    pub generator: Box<str>,
    /// What the generator was given for it, a JSON object: the layers of a flat world or its single
    /// biome. Empty for nothing. It counts only when the world is made, also when it is made anew.
    pub generator_settings: Box<str>,
    /// Its seed; `None` as long as nobody has drawn or seen one.
    pub seed: Option<i64>,
    /// Whether villages, temples and so on are made in it.
    pub has_structures: bool,
    /// What an operator can change.
    pub properties: Properties,
    /// Texts for other plugins.
    pub meta: Meta,
}

/// The number the server gives a world when it is made and keeps in the world's folder. It says
/// which world something belongs to; a name can be used again.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Identity(pub u128);

/// What kind of world it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Environment {
    /// A world with a sky and day and night.
    #[default]
    Normal,
    /// A Nether.
    Nether,
    /// An End.
    End,
}

/// The server's generator for a world of a single biome.
pub const SINGLE_BIOME: &str = "single_biome_surface";

impl Entry {
    /// A world with the game's own generator and every property at its default.
    pub fn new(name: impl Into<Box<str>>, key: Key, environment: Environment) -> Self {
        Self {
            key,
            name: name.into(),
            identity: None,
            made: None,
            environment,
            generator: Box::default(),
            generator_settings: Box::default(),
            seed: None,
            has_structures: true,
            properties: Properties::default(),
            meta: Meta::default(),
        }
    }

    /// What coordinates are multiplied by on the way through a Nether portal: the property, or
    /// what the game does for this kind of world.
    pub fn scale(&self) -> f64 {
        let game = match self.environment {
            Environment::Nether => 8.0,
            Environment::Normal | Environment::End => 1.0,
        };
        self.properties.travel.scale.unwrap_or(game)
    }

    /// What players see: the alias with its colours, or the name.
    pub fn shown(&self) -> &str {
        let alias = &self.properties.look.alias;
        if alias.is_empty() { &self.name } else { alias }
    }
}

impl Environment {
    /// All of them, by the word commands and files use.
    pub const ALL: [(&'static str, Self); 3] = [
        ("normal", Self::Normal),
        ("nether", Self::Nether),
        ("the_end", Self::End),
    ];

    /// The one with this word, in any case.
    pub fn parse(word: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find(|(own, _)| own.eq_ignore_ascii_case(word))
            .map(|(_, environment)| environment)
    }

    /// Its word.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Nether => "nether",
            Self::End => "the_end",
        }
    }
}

impl Identity {
    /// Reads a UUID, with or without hyphens.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.replace('-', "");
        let is_uuid = digits.len() == 32 && digits.bytes().all(|b| b.is_ascii_hexdigit());
        let number = is_uuid.then(|| u128::from_str_radix(&digits, 16).ok());
        number.flatten().map(Self)
    }
}

impl fmt::Display for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = format!("{:032x}", self.0);
        let (a, b, c) = (&digits[..8], &digits[8..12], &digits[12..16]);
        write!(f, "{a}-{b}-{c}-{}-{}", &digits[16..20], &digits[20..])
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identities_come_back_from_their_text() {
        let identity = Identity(0x0123_4567_89ab_cdef_0011_2233_4455_6677);
        assert_eq!(identity.to_string(), "01234567-89ab-cdef-0011-223344556677");
        assert_eq!(Identity::parse(&identity.to_string()), Some(identity));
        assert_eq!(
            Identity::parse("+1234567-89ab-cdef-0011-223344556677"),
            None
        );
        assert_eq!(Identity::parse("no"), None);
    }

    #[test]
    fn environments_come_back_from_their_word() {
        for (word, environment) in Environment::ALL {
            assert_eq!(environment.word(), word);
            assert_eq!(Environment::parse(&word.to_uppercase()), Some(environment));
        }
    }

    #[test]
    fn a_nether_is_eight_times_smaller_unless_somebody_says_otherwise() {
        let key = Key::parse("arena_nether").unwrap();
        let mut world = Entry::new("arena_nether", key, Environment::Nether);
        assert!((world.scale() - 8.0).abs() < f64::EPSILON);
        world.properties.travel.scale = Some(2.5);
        assert!((world.scale() - 2.5).abs() < f64::EPSILON);
    }
}
