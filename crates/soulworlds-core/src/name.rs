//! What worlds are called: names, keys, and which texts are neither.
//!
//! A name such as `Arena` keeps its capitals for display, the key the server knows the world by,
//! `minecraft:arena`, has none. So `Arena` and `arena` cannot both exist.

use std::fmt;
use std::sync::Arc;

use soulkit::message::Message;

/// The namespace of worlds that name none.
const DEFAULT: &str = "minecraft:";
/// The longest name. Folders are called like worlds, and no system takes more than 255 bytes.
const LONGEST: usize = 128;

/// The key the server knows a world by, such as `minecraft:arena`. Cheap to clone.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(Arc<str>);

/// Why a text cannot name a new world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotName {
    /// There is nothing.
    Empty,
    /// It is longer than the 128 letters a folder may have safely.
    TooLong,
    /// It has a space; an alias may have some.
    Space,
    /// It has this character, which no name may have.
    Character(char),
    /// It begins or ends with a dot, which means another folder or gets lost on some systems.
    Dot,
}

impl NotName {
    /// What is wrong, and what to type instead.
    pub fn message(self) -> Message {
        match self {
            Self::Empty => Message::new("world.name.empty"),
            Self::TooLong => Message::new("world.name.too-long").arg(LONGEST.to_string()),
            Self::Space => Message::new("world.name.space"),
            Self::Character(found) => {
                Message::new("world.name.character").arg(Message::text(found))
            }
            Self::Dot => Message::new("world.name.dot"),
        }
    }
}

impl Key {
    /// The key a text means, with or without `minecraft:`, in any case. `None` if no world can have
    /// it. A data pack's keys may have a `/`.
    ///
    /// ```
    /// use soulworlds_core::name::Key;
    ///
    /// assert_eq!(Key::parse("Arena").unwrap().as_str(), "minecraft:arena");
    /// assert_eq!(Key::parse("sky:islands").unwrap().namespace(), "sky");
    /// assert_eq!(Key::parse("The Arena"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        id(&text.to_ascii_lowercase()).map(|id| Self(id.into()))
    }

    /// That of the main world.
    pub fn main() -> Self {
        Self("minecraft:overworld".into())
    }

    /// The whole key.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The part before the colon.
    pub fn namespace(&self) -> &str {
        self.parts().0
    }

    /// The part behind the colon.
    pub fn path(&self) -> &str {
        self.parts().1
    }

    /// The key as short as it can be typed: without `minecraft:`.
    pub fn short(&self) -> &str {
        self.0.strip_prefix(DEFAULT).unwrap_or(&self.0)
    }

    /// Whether it is the server's own world, its Nether or its End.
    pub fn is_main(&self) -> bool {
        matches!(self.short(), "overworld" | "the_nether" | "the_end")
    }

    fn parts(&self) -> (&str, &str) {
        // Every key has a colon.
        self.0.split_once(':').unwrap_or(("", &self.0))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Reads the name of a world that is to be made: what it is shown as, and its key.
///
/// ```
/// use soulworlds_core::name::{NotName, new_world};
///
/// let (name, key) = new_world("Arena").unwrap();
/// assert_eq!((&*name, key.as_str()), ("Arena", "minecraft:arena"));
/// let (name, key) = new_world("sky:islands").unwrap();
/// assert_eq!((&*name, key.as_str()), ("sky_islands", "sky:islands"));
/// assert_eq!(new_world("The Arena"), Err(NotName::Space));
/// ```
pub fn new_world(text: &str) -> Result<(Box<str>, Key), NotName> {
    if text.len() > LONGEST {
        return Err(NotName::TooLong);
    }
    let (space, path) = text.split_once(':').unwrap_or(("minecraft", text));
    for part in [space, path] {
        if part.is_empty() {
            return Err(NotName::Empty);
        }
        if part.contains(' ') {
            return Err(NotName::Space);
        }
        let is_wrong = |c: &char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-' | '.');
        if let Some(found) = part.chars().find(is_wrong) {
            return Err(NotName::Character(found));
        }
        if part.starts_with('.') || part.ends_with('.') {
            return Err(NotName::Dot);
        }
    }
    let name = if space.eq_ignore_ascii_case("minecraft") {
        path.to_owned()
    } else {
        format!("{space}_{path}")
    };
    let key = Key(format!("{space}:{path}").to_ascii_lowercase().into());
    Ok((name.into(), key))
}

/// The id of something in the game with its namespace; `None` if it is none.
pub(crate) fn id(text: &str) -> Option<String> {
    let (space, path) = text.split_once(':').unwrap_or(("minecraft", text));
    let is_made_of = |part: &str, more: &[u8]| {
        let is_known = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || more.contains(&b);
        !part.is_empty() && part.bytes().all(is_known)
    };
    let is_id = is_made_of(space, b"_-.") && is_made_of(path, b"_-./");
    is_id.then(|| format!("{space}:{path}"))
}

/// A text without its colours, `&a` and `&#rrggbb`, for comparing aliases.
pub fn without_colors(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['&', '§']) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let mut behind = from.chars();
        let sign = behind.next().unwrap_or_default();
        let after = behind.as_str();
        let hex = after.strip_prefix('#').and_then(|hex| hex.get(..6));
        if hex.is_some_and(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit())) {
            rest = &after[7..];
        } else if after.starts_with(|c: char| "0123456789abcdefklmnorABCDEFKLMNOR".contains(c)) {
            rest = &after[1..];
        } else {
            out.push(sign);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Whether a text fits a pattern in which `*` stands for anything, in any case.
pub(crate) fn fits(pattern: &str, text: &str) -> bool {
    let (pattern, text) = (pattern.as_bytes(), text.as_bytes());
    // Where to go on if what the last star stands for was too short.
    let (mut at, mut star) = ((0, 0), None);
    while at.1 < text.len() {
        match pattern.get(at.0) {
            Some(b'*') => {
                star = Some(at);
                at.0 += 1;
            }
            Some(sign) if sign.eq_ignore_ascii_case(&text[at.1]) => at = (at.0 + 1, at.1 + 1),
            _ => {
                let Some(last) = &mut star else {
                    return false;
                };
                last.1 += 1;
                at = (last.0 + 1, last.1);
            }
        }
    }
    pattern[at.0..].iter().all(|&sign| sign == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_that_name_no_new_world_say_why() {
        for (text, why) in [
            ("", NotName::Empty),
            ("sky:", NotName::Empty),
            ("a b", NotName::Space),
            ("a/b", NotName::Character('/')),
            ("a:b:c", NotName::Character(':')),
            ("ärena", NotName::Character('ä')),
            ("..", NotName::Dot),
            ("arena.", NotName::Dot),
            (&"a".repeat(129), NotName::TooLong),
        ] {
            assert_eq!(new_world(text), Err(why), "{text}");
        }
        assert!(new_world("Old-Arena_1.2").is_ok());
    }

    #[test]
    fn keys_are_short_where_they_can_be() {
        let short = |text| Key::parse(text).map(|key| key.short().to_owned());
        assert_eq!(short("minecraft:Arena").as_deref(), Some("arena"));
        assert_eq!(short("sky:a/b").as_deref(), Some("sky:a/b"));
        assert_eq!(short("a:b:c"), None);
        assert!(Key::parse("the_end").unwrap().is_main());
        assert!(!Key::parse("sky:the_end").unwrap().is_main());
    }

    #[test]
    fn colors_are_taken_out_and_other_signs_stay() {
        assert_eq!(without_colors("&aThe &lArena"), "The Arena");
        assert_eq!(without_colors("&#ffaa00Gold§r & Silver&"), "Gold & Silver&");
        assert_eq!(without_colors("&#12"), "&#12");
        assert_eq!(without_colors("&#ä12345"), "&#ä12345");
    }
}
