//! Small files of ours that nobody edits: intents of unfinished work and what is known about kept
//! worlds.

use std::fmt;

use soulkit::message::Message;
use toml_edit::{Array, DocumentMut, Item, Value};

use crate::name::Key;
use crate::store::{entry_from_text, entry_to_text};
use crate::world::{Entry, Identity};

/// Values with names, as intents and `kept.toml` have them.
#[derive(Clone, Debug, Default)]
pub struct Fields(DocumentMut);

/// Why an intent cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// It is no TOML, or no text at all.
    Damaged,
    /// This is missing or wrong.
    Missing(&'static str),
    /// Nobody here knows such an operation.
    Unknown,
}

impl NotRead {
    pub(crate) fn message(&self) -> Message {
        match self {
            Self::Damaged => Message::new("work.intent.damaged"),
            Self::Missing(field) => Message::new("work.intent.missing").arg(*field),
            Self::Unknown => Message::new("work.intent.unknown"),
        }
    }
}

impl fmt::Display for Fields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Fields {
    pub(crate) fn read(text: &str) -> Result<Self, NotRead> {
        text.parse().map(Self).map_err(|_| NotRead::Damaged)
    }

    pub(crate) fn put_whole(&mut self, name: &str, number: u64) {
        // What a file can hold is more than anybody has.
        let number = i64::try_from(number).unwrap_or(i64::MAX);
        self.0[name] = Item::Value(number.into());
    }

    pub(crate) fn put_flag(&mut self, name: &str, flag: bool) {
        self.0[name] = Item::Value(flag.into());
    }

    pub(crate) fn whole(&self, name: &'static str) -> Result<u64, NotRead> {
        let number = self.0.get(name).and_then(Item::as_integer);
        let number = number.and_then(|number| u64::try_from(number).ok());
        number.ok_or(NotRead::Missing(name))
    }

    pub(crate) fn flag(&self, name: &'static str) -> Result<bool, NotRead> {
        let flag = self.0.get(name).and_then(Item::as_bool);
        flag.ok_or(NotRead::Missing(name))
    }

    pub(crate) fn put(&mut self, name: &str, text: &str) {
        self.0[name] = Item::Value(text.into());
    }

    pub(crate) fn put_numbers(&mut self, name: &str, numbers: &[f64]) {
        let numbers: Array = numbers.iter().copied().collect();
        self.0[name] = Item::Value(Value::Array(numbers));
    }

    /// A world with everything known about it, as `worlds.toml` has it.
    pub(crate) fn put_entry(&mut self, name: &str, entry: &Entry) {
        self.put(name, &entry_to_text(entry));
    }

    pub(crate) fn text(&self, name: &'static str) -> Result<&str, NotRead> {
        let text = self.0.get(name).and_then(Item::as_str);
        text.ok_or(NotRead::Missing(name))
    }

    pub(crate) fn key(&self, name: &'static str) -> Result<Key, NotRead> {
        Key::parse(self.text(name)?).ok_or(NotRead::Missing(name))
    }

    /// `None` if there is none.
    pub(crate) fn identity(&self, name: &'static str) -> Result<Option<Identity>, NotRead> {
        if !self.0.contains_key(name) {
            return Ok(None);
        }
        let identity = Identity::parse(self.text(name)?);
        identity.map(Some).ok_or(NotRead::Missing(name))
    }

    /// `None` if there are none.
    pub(crate) fn numbers(&self, name: &'static str) -> Result<Option<Vec<f64>>, NotRead> {
        let Some(item) = self.0.get(name) else {
            return Ok(None);
        };
        let numbers = item.as_array().and_then(|numbers| {
            let numbers = numbers.iter().map(Value::as_float);
            numbers.collect::<Option<Vec<_>>>()
        });
        numbers.map(Some).ok_or(NotRead::Missing(name))
    }

    pub(crate) fn entry(&self, name: &'static str) -> Result<Entry, NotRead> {
        entry_from_text(self.text(name)?).map_err(|_| NotRead::Missing(name))
    }
}
