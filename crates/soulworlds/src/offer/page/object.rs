//! A thing of a page as values, and what the fields for them look like.

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use soulkit::config;
use soulkit_api::panel::{Block, Choice as Word, LEGACY, Mark, Shape};
use soulkit_api::{Fields, Form, Unknown, Value, Wrong};
use soulkit_server::sdk::calls::Data;
use soulworlds_core::world::property::{Choice, Part, Property, UNSET};

/// Values by their paths.
pub type Values = BTreeMap<String, Data>;

/// So many entries a list has at most.
const MOST: usize = 1000;

/// What a page is about.
pub trait Sort: Send + Sync + 'static {
    /// The value as SoulWorlds itself writes it. `None` if it cannot be read: that is refused later,
    /// with the reason.
    fn tidy(path: &str, value: &Data) -> Option<Data>;

    /// What a new one has where nobody says anything.
    fn usual() -> Values {
        Values::new()
    }
}

/// A thing of a page.
pub struct Object<S>(pub Values, PhantomData<fn() -> S>);

impl<S> Object<S> {
    pub const fn new(values: Values) -> Self {
        Self(values, PhantomData)
    }
}

impl<S> Clone for Object<S> {
    fn clone(&self) -> Self {
        Self::new(self.0.clone())
    }
}

impl<S> fmt::Debug for Object<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<S: Sort> Value for Object<S> {
    fn form() -> Form {
        Values::form()
    }

    fn into_data(self) -> Data {
        Data::Fields(self.0)
    }

    fn read(data: &Data, unknown: Unknown) -> Result<Self, Wrong> {
        let mut values = Values::read(data, unknown)?;
        for (path, value) in &mut values {
            if let Some(tidy) = S::tidy(path, value) {
                *value = tidy;
            }
        }
        Ok(Self::new(values))
    }

    fn size(&self) -> usize {
        self.0.size()
    }
}

impl<S: Sort> Fields for Object<S> {}

/// A value as somebody would type it.
pub fn typed(data: &Data) -> String {
    match data {
        Data::Text(text) => text.clone(),
        Data::Bool(on) => on.to_string(),
        Data::Int(number) => number.to_string(),
        Data::Float(number) => number.to_string(),
        Data::List(all) => all.iter().map(typed).collect::<Vec<_>>().join(","),
        _ => String::new(),
    }
}

pub fn texts<T: Into<String>>(all: impl IntoIterator<Item = T>) -> Data {
    Data::List(all.into_iter().map(|one| Data::Text(one.into())).collect())
}

/// What is typed, as the value of a field with this shape.
fn sent(text: &str, shape: &config::Shape, is_list: bool) -> Data {
    if is_list {
        return texts(text.split(',').filter(|one| !one.is_empty()));
    }
    let number = match shape {
        config::Shape::Switch => text.parse().ok().map(Data::Bool),
        config::Shape::Whole { .. } => text.parse().ok().map(Data::Int),
        config::Shape::Decimal { .. } => text.parse().ok().map(Data::Float),
        _ => None,
    };
    number.unwrap_or_else(|| text.into())
}

/// The value of a property of a world.
pub fn value(part: Part, text: &str) -> Data {
    sent(text, &part.shape(), part.is_list())
}

/// The value of a property of something else.
pub fn value_of<T>(property: &Property<T>, of: &T) -> Data {
    sent(&property.get(of), &property.shape(), false)
}

/// `respawn-world` as people read it.
pub fn title(name: &str) -> String {
    let name = name.replace(['-', '_'], " ");
    let mut letters = name.chars();
    let first = letters.next().map(|first| first.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

/// What stands in the explanation of a property, in one paragraph.
fn help(about: &str) -> String {
    about.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a field for a property needs to know of it.
pub struct About {
    pub path: String,
    pub title: String,
    pub help: &'static str,
    pub shape: config::Shape,
    pub is_list: bool,
    pub choices: Vec<Choice>,
    pub none: Option<&'static str>,
    pub default: Data,
}

impl About {
    pub fn field(self, mark: Mark) -> Block {
        let of = |choice: &Choice| match choice {
            Choice::World => "world",
            Choice::Being => "being",
            Choice::Item => "item",
            Choice::Word(_) => "",
        };
        let kinds: Vec<_> = self.choices.iter().map(of).collect();
        let shape = if self.is_list {
            Shape::list(Shape::text(1, None), MOST)
        } else {
            match &self.shape {
                config::Shape::Switch => Shape::yes_no(),
                config::Shape::Whole { from, to, .. } => Shape::whole(*from, *to),
                config::Shape::Decimal { from, to, .. } => Shape::decimal(*from, *to),
                config::Shape::Word { words, .. } => {
                    Shape::word(words.iter().map(|word| Word::new(&**word)))
                }
                config::Shape::Text { least, most, .. } if self.path == "alias" => {
                    Shape::text(*least, *most).markup(LEGACY)
                }
                config::Shape::Text { least, most, .. } => Shape::text(*least, *most),
                _ => Shape::checked(),
            }
        };
        let mut block = Block::field(&*self.path, self.title, shape)
            .help(help(self.help))
            .default(self.default)
            .mark(mark);
        if let Some(none) = self.none.filter(|none| !none.is_empty()) {
            block = block.none(sent(none, &self.shape, false));
            block = block.none_title(if none == UNSET {
                "Leave it as it is"
            } else {
                "As the server has it"
            });
        }
        if kinds.iter().any(|kind| !kind.is_empty()) {
            block = block.options();
        }
        block
    }
}

/// A value nobody changes here.
pub fn shown(path: &str, title: &str, shape: Shape) -> Block {
    Block::field(path, title, shape).mark(Mark::Locked)
}

/// A field that a button asks for.
pub fn asked(path: &str, title: &str, shape: Shape) -> Block {
    Block::field(path, title, shape).mark(Mark::Normal)
}

/// The first value that is not as it was wanted, and what it is.
pub fn other(wanted: &Values, is: &Values) -> Option<(String, Option<Data>)> {
    let mut paths = wanted.keys().chain(is.keys());
    let path = paths.find(|path| wanted.get(*path) != is.get(*path))?;
    Some((path.clone(), is.get(path).cloned()))
}
