//! What a property may be, and how it is read and written.

use std::fmt::Display;
use std::str::FromStr;

use soulkit::config::Shape;
use soulkit::message::Message;

use crate::name::{Key, id};

/// The word for "as the server or the game has it".
pub const UNSET: &str = "@unset";
/// The word for the server's own number.
const SERVER: &str = "@bukkit";
/// The longest text, in characters.
const LONGEST: usize = 256;

/// What a property looks like in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A number or a switch without quotes; what is neither has some.
    Plain,
    /// A text in quotes.
    Text,
    /// A list of texts.
    List,
}

/// Something that may be typed for a property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// This word.
    Word(&'static str),
    /// Any world.
    World,
    /// Any kind of being.
    Being,
    /// Any item.
    Item,
}

/// What a property may be.
pub(crate) trait Kind {
    type Value: PartialEq;
    const FORM: Form;

    /// Reads a value, or says what it must be.
    fn read(&self, text: &str) -> Result<Self::Value, Message>;
    /// The value as it is typed.
    fn write(&self, value: &Self::Value) -> String;
    /// What can be suggested. Numbers and free texts are not.
    fn choices(&self) -> Vec<Choice> {
        Vec::new()
    }
    /// What [`Self::read`] takes, for programs that show it and let somebody change it. What only
    /// `read` knows is [`Shape::Checked`].
    fn shape(&self) -> Shape {
        Shape::Checked
    }
    /// What means "none" besides that.
    fn none(&self) -> Option<&'static str> {
        None
    }
}

/// The form of a kind.
pub(crate) const fn form<K: Kind>(_: &K) -> Form {
    K::FORM
}

/// Whether two values are the same.
pub(crate) fn is_same<T: PartialEq>(one: &T, other: &T) -> bool {
    one == other
}

/// `true` or `false`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Switch;

impl Kind for Switch {
    type Value = bool;
    const FORM: Form = Form::Plain;

    fn read(&self, text: &str) -> Result<bool, Message> {
        let is = |words: [&str; 3]| words.iter().any(|word| word.eq_ignore_ascii_case(text));
        if is(["true", "yes", "on"]) {
            Ok(true)
        } else if is(["false", "no", "off"]) {
            Ok(false)
        } else {
            Err(Message::new("common.config.not-switch"))
        }
    }

    fn write(&self, value: &bool) -> String {
        value.to_string()
    }

    fn choices(&self) -> Vec<Choice> {
        vec![Choice::Word("true"), Choice::Word("false")]
    }

    fn shape(&self) -> Shape {
        Shape::Switch
    }
}

/// A whole number between two others, both included.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Whole<T>(pub T, pub T);

impl<T: Copy + PartialOrd + Display + FromStr> Kind for Whole<T> {
    type Value = T;
    const FORM: Form = Form::Plain;

    fn read(&self, text: &str) -> Result<T, Message> {
        let number = text.parse().ok();
        let number = number.filter(|number| (self.0..=self.1).contains(number));
        number.ok_or_else(|| {
            Message::new("common.config.not-whole")
                .arg(self.0.to_string())
                .arg(self.1.to_string())
        })
    }

    fn write(&self, value: &T) -> String {
        value.to_string()
    }

    fn shape(&self) -> Shape {
        let end = |end: &T| end.to_string().parse();
        match (end(&self.0), end(&self.1)) {
            (Ok(from), Ok(to)) => Shape::Whole { from, to },
            _ => Shape::Checked,
        }
    }
}

/// A number of chunks the server takes as a distance, or 0 for its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Distance;

impl Kind for Distance {
    type Value = u8;
    const FORM: Form = Form::Plain;

    fn read(&self, text: &str) -> Result<u8, Message> {
        let own = (text == "0").then_some(0);
        let far = || Whole(2, 32).read(text);
        own.map_or_else(far, Ok).map_err(|_| {
            Message::new("world.property.not-a-distance")
                .arg("2")
                .arg("32")
        })
    }

    fn write(&self, value: &u8) -> String {
        value.to_string()
    }

    fn shape(&self) -> Shape {
        Shape::Whole { from: 2, to: 32 }
    }

    fn none(&self) -> Option<&'static str> {
        Some("0")
    }
}

/// A number between two others, both included.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Decimal(pub f64, pub f64);

impl Kind for Decimal {
    type Value = f64;
    const FORM: Form = Form::Plain;

    fn read(&self, text: &str) -> Result<f64, Message> {
        let number = text.parse().ok();
        let number = number.filter(|number| (self.0..=self.1).contains(number));
        number.ok_or_else(|| {
            Message::new("common.config.not-decimal")
                .arg(self.0)
                .arg(self.1)
        })
    }

    fn write(&self, value: &f64) -> String {
        value.to_string()
    }

    fn shape(&self) -> Shape {
        Shape::Decimal {
            from: self.0,
            to: self.1,
        }
    }
}

/// One of some words. Several may stand for the same; the first of them is written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OneOf<T: 'static>(pub &'static [(&'static str, T)]);

impl<T: Copy + PartialEq> OneOf<T> {
    fn words(&self) -> impl Iterator<Item = &'static str> {
        let all = self.0;
        let is_first =
            move |at: usize, value: &T| all.iter().position(|(_, own)| own == value) == Some(at);
        let first = all.iter().enumerate();
        first
            .filter(move |(at, (_, value))| is_first(*at, value))
            .map(|(_, (word, _))| *word)
    }
}

impl<T: Copy + PartialEq> Kind for OneOf<T> {
    type Value = T;
    const FORM: Form = Form::Text;

    fn read(&self, text: &str) -> Result<T, Message> {
        let mut all = self.0.iter();
        let found = all.find(|(word, _)| word.eq_ignore_ascii_case(text));
        found.map(|(_, value)| *value).ok_or_else(|| {
            let words: Vec<_> = self.words().collect();
            Message::new("common.not-in-list").arg(words.join(", "))
        })
    }

    fn write(&self, value: &T) -> String {
        let found = self.0.iter().find(|(_, own)| own == value);
        found.map_or("", |(word, _)| word).to_owned()
    }

    fn choices(&self) -> Vec<Choice> {
        self.words().map(Choice::Word).collect()
    }

    fn shape(&self) -> Shape {
        Shape::Word(self.words().collect())
    }
}

/// Any text on one line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line;

impl Kind for Line {
    type Value = Box<str>;
    const FORM: Form = Form::Text;

    fn read(&self, text: &str) -> Result<Box<str>, Message> {
        if text.chars().count() > LONGEST || text.contains(char::is_control) {
            return Err(Message::new("world.property.not-a-line").arg(LONGEST.to_string()));
        }
        Ok(text.into())
    }

    fn write(&self, value: &Box<str>) -> String {
        value.to_string()
    }

    fn shape(&self) -> Shape {
        Shape::Text {
            least: 0,
            most: Some(LONGEST),
        }
    }
}

/// Another kind, or [`UNSET`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct Unset<K>(pub K);

impl<K: Kind> Kind for Unset<K> {
    type Value = Option<K::Value>;
    const FORM: Form = K::FORM;

    fn read(&self, text: &str) -> Result<Self::Value, Message> {
        if text.eq_ignore_ascii_case(UNSET) {
            return Ok(None);
        }
        self.0.read(text).map(Some)
    }

    fn write(&self, value: &Self::Value) -> String {
        let value = value.as_ref();
        value.map_or_else(|| UNSET.to_owned(), |value| self.0.write(value))
    }

    fn choices(&self) -> Vec<Choice> {
        let mut choices = self.0.choices();
        choices.push(Choice::Word(UNSET));
        choices
    }

    fn shape(&self) -> Shape {
        self.0.shape()
    }

    fn none(&self) -> Option<&'static str> {
        Some(UNSET)
    }
}

/// The name or key of a world, which need not exist.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OneWorld;

impl Kind for OneWorld {
    type Value = Box<str>;
    const FORM: Form = Form::Text;

    fn read(&self, text: &str) -> Result<Box<str>, Message> {
        let is_name = Key::parse(text).is_some();
        let name = is_name.then(|| text.into());
        name.ok_or_else(|| Message::new("world.property.not-a-world"))
    }

    fn write(&self, value: &Box<str>) -> String {
        value.to_string()
    }

    fn choices(&self) -> Vec<Choice> {
        vec![Choice::World]
    }
}

/// A kind of beings, such as `minecraft:zombie`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OneBeing;

impl Kind for OneBeing {
    type Value = Box<str>;
    const FORM: Form = Form::Text;

    fn read(&self, text: &str) -> Result<Box<str>, Message> {
        let id = id(&text.to_ascii_lowercase()).map(Into::into);
        id.ok_or_else(|| Message::new("common.config.not-id"))
    }

    fn write(&self, value: &Box<str>) -> String {
        value.to_string()
    }

    fn choices(&self) -> Vec<Choice> {
        vec![Choice::Being]
    }

    fn shape(&self) -> Shape {
        Shape::Id
    }
}

/// Another kind, or nothing at all.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OrNothing<K>(pub K);

impl<K: Kind<Value = Box<str>>> Kind for OrNothing<K> {
    type Value = Box<str>;
    const FORM: Form = K::FORM;

    fn read(&self, text: &str) -> Result<Box<str>, Message> {
        if text.is_empty() {
            return Ok(Box::default());
        }
        self.0.read(text)
    }

    fn write(&self, value: &Box<str>) -> String {
        value.to_string()
    }

    fn choices(&self) -> Vec<Choice> {
        self.0.choices()
    }
}

/// Values of a kind with commas between them, each once, at most so many.
#[derive(Clone, Copy, Debug)]
pub(crate) struct List<K>(pub K, pub usize);

impl<K: Kind<Value = Box<str>>> Kind for List<K> {
    type Value = Box<[Box<str>]>;
    const FORM: Form = Form::List;

    fn read(&self, text: &str) -> Result<Self::Value, Message> {
        let mut list: Vec<Box<str>> = Vec::new();
        for text in text.split(',').filter(|_| !text.is_empty()) {
            let value = self.0.read(text.trim())?;
            if !list.iter().any(|own| own.eq_ignore_ascii_case(&value)) {
                list.push(value);
            }
            if list.len() > self.1 {
                return Err(Message::new("world.property.too-many").arg(self.1.to_string()));
            }
        }
        Ok(list.into())
    }

    fn write(&self, value: &Self::Value) -> String {
        value.join(",")
    }

    fn choices(&self) -> Vec<Choice> {
        self.0.choices()
    }

    fn shape(&self) -> Shape {
        Shape::List {
            of: Box::new(self.0.shape()),
            most: self.1,
        }
    }
}

/// A number the server has as well.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rate {
    /// It is not touched.
    #[default]
    Unset,
    /// The server's own number is set.
    Server,
    /// This number.
    Number(u32),
}

/// Reads and writes a [`Rate`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct AnyRate;

impl Kind for AnyRate {
    type Value = Rate;
    const FORM: Form = Form::Plain;

    fn read(&self, text: &str) -> Result<Rate, Message> {
        if text.eq_ignore_ascii_case(UNSET) {
            return Ok(Rate::Unset);
        }
        if text.eq_ignore_ascii_case(SERVER) {
            return Ok(Rate::Server);
        }
        let most = u32::MAX >> 1;
        Whole(0, most).read(text).map(Rate::Number).map_err(|_| {
            Message::new("world.property.not-a-rate")
                .arg(UNSET)
                .arg(SERVER)
        })
    }

    fn write(&self, value: &Rate) -> String {
        match value {
            Rate::Unset => UNSET.to_owned(),
            Rate::Server => SERVER.to_owned(),
            Rate::Number(number) => number.to_string(),
        }
    }

    fn choices(&self) -> Vec<Choice> {
        vec![Choice::Word(UNSET), Choice::Word(SERVER)]
    }
}
