//! The properties of worlds. A new one is one entry in the file of its group: name, default, what
//! it may be, and its explanation. Reading and writing files, `modify`, its suggestions, `info`,
//! the import and the reference come from that.
//!
//! ```
//! use soulworlds_core::world::property::{self, Properties};
//!
//! let mut arena = Properties::default();
//! let pvp = property::find("pvp").unwrap();
//! pvp.set(&mut arena, "false").unwrap();
//! assert!(!arena.play.pvp && !pvp.is_default(&arena));
//! assert_eq!(pvp.get(&arena), "false");
//! assert!(pvp.set(&mut arena, "maybe").is_err());
//! ```

mod access;
pub(crate) mod kind;
mod loading;
mod look;
mod part;
mod play;
mod respawn;
mod spawning;
mod travel;

use std::fmt;

use soulkit::config::Shape;
use soulkit::message::Message;

pub(crate) use access::AnyCurrency;
pub use access::{Access, Currency};
pub use kind::{Choice, Form, Rate, UNSET};
pub use loading::{Loading, Visit};
pub use look::Look;
pub use part::Part;
pub use play::{Difficulty, GameMode, Play};
pub use respawn::Respawn;
pub use spawning::{Beings, Spawn, Spawning};
pub use travel::{PortalForm, Travel};

/// What holds in a world and can be changed. Each group is one file here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Properties {
    /// What players see of it.
    pub look: Look,
    /// How it is played.
    pub play: Play,
    /// Who may come in, and for what.
    pub access: Access,
    /// Where somebody comes back who has died.
    pub respawn: Respawn,
    /// Portals of the game.
    pub travel: Travel,
    /// When it is loaded, and how much of it.
    pub loading: Loading,
    /// Which beings appear.
    pub spawning: Spawning,
}

/// The properties of a world by group, but for those of [`Spawning`], which each kind of beings
/// has for itself: [`Spawn::PROPERTIES`].
const GROUPS: [&[Property<Properties>]; 6] = [
    Look::PROPERTIES,
    Play::PROPERTIES,
    Access::PROPERTIES,
    Respawn::PROPERTIES,
    Travel::PROPERTIES,
    Loading::PROPERTIES,
];

/// All properties of a world in the order of the documentation, without those of [`Spawning`].
pub fn all() -> impl Iterator<Item = &'static Property<Properties>> {
    GROUPS.into_iter().flatten()
}

/// The property of a world with this name.
pub fn find(name: &str) -> Option<&'static Property<Properties>> {
    all().find(|property| property.is_called(name))
}

/// A property of `T` whatever its type is: it is read and written as text. A list is its values
/// with commas between them.
pub struct Property<T> {
    pub(crate) field: &'static str,
    /// What it does, for the reference and the comments in files.
    pub about: &'static str,
    /// What it looks like in a file.
    pub form: Form,
    pub(crate) choices: fn() -> Vec<Choice>,
    pub(crate) shape: fn() -> Shape,
    pub(crate) none: fn() -> Option<&'static str>,
    pub(crate) read: fn(&mut T, &str) -> Result<(), Message>,
    pub(crate) write: fn(&T) -> String,
    pub(crate) is_default: fn(&T) -> bool,
    pub(crate) reset: fn(&mut T),
}

impl<T> Property<T> {
    /// Its name in commands and files, such as `allow-flight`.
    pub fn name(&self) -> String {
        self.field.replace('_', "-")
    }

    /// Whether this is its name, in any case.
    pub fn is_called(&self, name: &str) -> bool {
        let same = |(own, typed): (u8, u8)| match own {
            b'_' => typed == b'-',
            own => own == typed.to_ascii_lowercase(),
        };
        self.field.len() == name.len() && self.field.bytes().zip(name.bytes()).all(same)
    }

    /// What may be typed for it, or for one value of a list.
    pub fn choices(&self) -> Vec<Choice> {
        (self.choices)()
    }

    /// What it may be, for programs that show it and let somebody change it. [`Self::set`] has the
    /// last word.
    pub fn shape(&self) -> Shape {
        (self.shape)()
    }

    /// The value that means "none" or "as the server says" and need not fit the shape.
    pub fn none(&self) -> Option<&'static str> {
        (self.none)()
    }

    /// Its value.
    pub fn get(&self, of: &T) -> String {
        (self.write)(of)
    }

    /// Sets it, or says what it must be and changes nothing.
    pub fn set(&self, of: &mut T, text: &str) -> Result<(), Message> {
        (self.read)(of, text)
    }

    /// Adds values to a list. What is there already stays as it is.
    pub fn add(&self, of: &mut T, text: &str) -> Result<(), Message> {
        self.expect_list()?;
        let list = self.get(of);
        if list.is_empty() {
            return self.set(of, text);
        }
        self.set(of, &format!("{list},{text}"))
    }

    /// Takes values out of a list, or says that one is not there and changes nothing.
    pub fn remove(&self, of: &mut T, text: &str) -> Result<(), Message>
    where
        T: Default,
    {
        self.expect_list()?;
        // As the list has them, such as with `minecraft:` in front.
        let mut typed = T::default();
        self.set(&mut typed, text)?;
        let typed = self.get(&typed);
        let list = self.get(of);
        let mut left: Vec<_> = list.split(',').collect();
        for value in typed.split(',') {
            let at = left.iter().position(|own| own.eq_ignore_ascii_case(value));
            let at = at.ok_or_else(|| Message::new("world.property.not-there").arg(value))?;
            left.remove(at);
        }
        self.set(of, &left.join(","))
    }

    fn expect_list(&self) -> Result<(), Message> {
        if self.form == Form::List {
            Ok(())
        } else {
            Err(Message::new("world.property.not-a-list").arg(self.name()))
        }
    }

    /// Whether it is what it is as long as nobody changes it.
    pub fn is_default(&self, of: &T) -> bool {
        (self.is_default)(of)
    }

    /// Sets it back to that.
    pub fn reset(&self, of: &mut T) {
        (self.reset)(of);
    }
}

impl<T> fmt::Debug for Property<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Property").field(&self.field).finish()
    }
}

/// Declares a group of properties: the structure, its defaults, and `PROPERTIES`, which reads and
/// writes each of them in the whole `of` in which the group is found at a path.
macro_rules! properties {
    ($(#[doc = $about:literal])* pub struct $name:ident of $all:ty, |$at:ident| $path:expr, {
        $($(#[doc = $doc:literal])* $field:ident: $type:ty = $default:expr => $kind:expr),* $(,)?
    }) => {
        $(#[doc = $about])*
        #[derive(Clone, Debug, PartialEq)]
        #[allow(
            clippy::struct_excessive_bools,
            reason = "switches are independent of each other"
        )]
        pub struct $name { $($(#[doc = $doc])* pub $field: $type),* }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default),* }
            }
        }

        impl $name {
            /// Its properties, whatever their types are.
            pub const PROPERTIES: &'static [$crate::world::property::Property<$all>] =
                &[$($crate::world::property::Property {
                    field: stringify!($field),
                    about: concat!($($doc, "\n"),*),
                    form: $crate::world::property::kind::form(&$kind),
                    choices: || $crate::world::property::kind::Kind::choices(&$kind),
                    shape: || $crate::world::property::kind::Kind::shape(&$kind),
                    none: || $crate::world::property::kind::Kind::none(&$kind),
                    read: |$at, text| {
                        $path.$field = $crate::world::property::kind::Kind::read(&$kind, text)?;
                        Ok(())
                    },
                    write: |$at| {
                        $crate::world::property::kind::Kind::write(&$kind, &$path.$field)
                    },
                    is_default: |$at| {
                        let default: $type = $default;
                        $crate::world::property::kind::is_same(&$path.$field, &default)
                    },
                    reset: |$at| $path.$field = $default,
                }),*];
        }
    };
}
pub(crate) use properties;

#[cfg(test)]
mod tests {
    use soulkit::testing::Rng;

    use super::*;

    /// Every property reads what it writes, shows its default, and is explained.
    fn check<T: Default + Clone + PartialEq + fmt::Debug>(properties: &[Property<T>]) {
        for property in properties {
            let mut of = T::default();
            let default = property.get(&of);
            assert!(property.is_default(&of), "{property:?}");
            assert_eq!(property.set(&mut of, &default), Ok(()), "{property:?}");
            assert_eq!(of, T::default(), "{property:?}");
            assert!(property.about.trim().ends_with('.'), "{property:?}");
            for choice in property.choices() {
                let text = match choice {
                    Choice::Word(word) => word,
                    Choice::World => "Arena",
                    Choice::Being => "zombie",
                    Choice::Item => "diamond",
                };
                assert_eq!(property.set(&mut of, text), Ok(()), "{property:?} {text}");
                let (now, written) = (of.clone(), property.get(&of));
                assert_eq!(property.set(&mut of, &written), Ok(()), "{property:?}");
                assert_eq!(of, now, "{property:?}");
            }
            property.reset(&mut of);
            assert_eq!(of, T::default(), "{property:?}");
        }
    }

    #[test]
    fn every_property_reads_what_it_writes() {
        GROUPS.into_iter().for_each(check);
        check(Spawn::PROPERTIES);
    }

    #[test]
    fn a_shape_says_what_is_taken() {
        let one = |shape: &Shape| match shape {
            Shape::Switch => vec!["true".to_owned()],
            Shape::Whole { from, to, .. } => vec![from.to_string(), to.to_string()],
            Shape::Decimal { from, to, .. } => vec![from.to_string(), to.to_string()],
            Shape::Text { most, .. } => vec!["ä".repeat(most.unwrap_or(1))],
            Shape::Word { words, .. } => words.iter().map(ToString::to_string).collect(),
            Shape::Id => vec!["minecraft:cow".to_owned()],
            _ => Vec::new(),
        };
        for property in all() {
            let mut texts = match property.shape() {
                Shape::List { of, .. } => one(&of),
                shape => one(&shape),
            };
            texts.extend(property.none().map(str::to_owned));
            for text in texts {
                let mut of = Properties::default();
                assert_eq!(property.set(&mut of, &text), Ok(()), "{property:?} {text}");
            }
            let mut of = Properties::default();
            if let Shape::Whole { from, .. } = property.shape() {
                let below = (from - 1).to_string();
                assert!(
                    property.set(&mut of, &below).is_err(),
                    "{property:?} {below}"
                );
            }
        }
    }

    #[test]
    fn names_differ_and_are_found_in_any_case() {
        let mut names: Vec<_> = all().map(Property::name).collect();
        for name in &names {
            assert_eq!(find(&name.to_uppercase()).unwrap().name(), *name);
        }
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
        assert!(find("allow_flight").is_none() && find("").is_none());
    }

    #[test]
    fn lists_grow_and_shrink_by_values() {
        let mut arena = Properties::default();
        let list = find("world-blacklist").unwrap();
        assert_eq!(list.add(&mut arena, "Lobby,mine"), Ok(()));
        assert_eq!(list.add(&mut arena, "lobby"), Ok(()));
        assert_eq!(list.get(&arena), "Lobby,mine");
        assert!(list.add(&mut arena, "two words").is_err());
        assert!(list.remove(&mut arena, "mine,nowhere").is_err());
        assert_eq!(list.remove(&mut arena, "LOBBY"), Ok(()));
        assert_eq!(list.get(&arena), "mine");
        assert_eq!(list.remove(&mut arena, "mine"), Ok(()));
        assert!(list.is_default(&arena));
        assert!(find("pvp").unwrap().add(&mut arena, "true").is_err());

        let mut monsters = Spawn::default();
        let mut properties = Spawn::PROPERTIES.iter();
        let exceptions = properties.find(|one| one.is_called("exceptions")).unwrap();
        assert_eq!(exceptions.set(&mut monsters, "zombie"), Ok(()));
        assert_eq!(exceptions.remove(&mut monsters, "minecraft:zombie"), Ok(()));
        assert!(monsters.exceptions.is_empty());
    }

    #[test]
    fn random_texts_do_no_harm() {
        let mut random = Rng::new(3);
        let signs: Vec<char> = "0123456789-+.,:@&#eEinfa tru\n\"ä".chars().collect();
        for _ in 0..500 {
            let length = random.below(12);
            let text: String = (0..length).filter_map(|_| random.pick(&signs)).collect();
            for property in all() {
                let mut of = Properties::default();
                match property.set(&mut of, &text) {
                    Ok(()) => {
                        let written = property.get(&of);
                        let mut again = Properties::default();
                        assert_eq!(property.set(&mut again, &written), Ok(()), "{text:?}");
                        assert_eq!(of, again, "{property:?} {text:?}");
                    }
                    Err(_) => assert_eq!(of, Properties::default(), "{property:?} {text:?}"),
                }
            }
        }
    }
}
