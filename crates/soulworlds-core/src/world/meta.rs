//! Texts other plugins and placeholders find at a world.

use std::collections::BTreeMap;

use soulkit::message::Message;

/// How many texts a world may have.
const MOST: usize = 100;
/// The longest key and the longest text, in characters.
const LONGEST: usize = 1000;

/// Texts by key. Bounded, since other plugins may write here as well.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meta(BTreeMap<Box<str>, Box<str>>);

/// Why a text is not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMeta {
    /// The key is empty or has a space.
    Key,
    /// Key or text is longer than 1,000 characters.
    TooLong,
    /// The world has 100 already.
    TooMany,
}

impl NotMeta {
    /// What is wrong.
    pub fn message(self) -> Message {
        match self {
            Self::Key => Message::new("world.meta.key"),
            Self::TooLong => Message::new("world.meta.too-long").arg(LONGEST.to_string()),
            Self::TooMany => Message::new("world.meta.too-many").arg(MOST.to_string()),
        }
    }
}

impl Meta {
    /// The text of a key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(|text| &**text)
    }

    /// Sets the text of a key.
    pub fn set(&mut self, key: &str, text: &str) -> Result<(), NotMeta> {
        if key.is_empty() || key.contains(char::is_whitespace) {
            return Err(NotMeta::Key);
        }
        if [key, text]
            .iter()
            .any(|text| text.chars().count() > LONGEST)
        {
            return Err(NotMeta::TooLong);
        }
        if self.0.len() >= MOST && !self.0.contains_key(key) {
            return Err(NotMeta::TooMany);
        }
        self.0.insert(key.into(), text.into());
        Ok(())
    }

    /// Takes a key out; answers whether it was there.
    pub fn remove(&mut self, key: &str) -> bool {
        self.0.remove(key).is_some()
    }

    /// All of them by key.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &str)> {
        self.0.iter().map(|(key, text)| (&**key, &**text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_bound_for_everything() {
        let mut meta = Meta::default();
        assert_eq!(meta.set("two words", ""), Err(NotMeta::Key));
        assert_eq!(meta.set("long", &"ä".repeat(1001)), Err(NotMeta::TooLong));
        for number in 0..100 {
            assert_eq!(meta.set(&number.to_string(), &"ä".repeat(1000)), Ok(()));
        }
        assert_eq!(meta.set("more", ""), Err(NotMeta::TooMany));
        assert_eq!(meta.set("7", "changed"), Ok(()));
        assert_eq!(meta.get("7"), Some("changed"));
        assert!(meta.remove("7") && !meta.remove("7"));
    }
}
