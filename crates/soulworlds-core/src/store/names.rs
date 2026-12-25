//! Files with a table for each thing that has a name. A new one is a [`Kept`] with its line in
//! [`Known`](super::Known).

use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use toml_edit::{Document, DocumentMut, Item, Table, TableLike};

use super::known::{put, text};
use super::versions;
use super::worlds::{line_at, table_in};
use crate::named::{All, Named};

/// The newest format this version knows.
const VERSION: i64 = 1;

/// Something with a name that stands in a file of its own kind.
pub(crate) trait Kept: Named + PartialEq + Sized {
    /// The name of the file.
    const FILE: &'static str;
    /// The table that holds all of them.
    const TABLE: &'static str;
    /// What a new file begins with.
    const HEAD: &'static str;
    /// The key of the text that says what a file that cannot be read means.
    const CLOSED: &'static str;
    /// Whether one mistake closes the file, because the rest alone would do harm.
    const IS_WHOLE: bool = false;

    /// Fills its own table, which is empty.
    fn write(&self, set: &mut dyn FnMut(&str, Item));

    /// Reads its own table, or says what is wrong with it.
    fn read(name: &str, item: &Item) -> Result<Self, Message>;

    /// Those that are there as long as there is no file.
    fn first() -> Vec<Self> {
        Vec::new()
    }

    /// Whether they can be in one file. Otherwise says which one is wrong and why.
    fn check(_all: &[Self]) -> Result<(), (&str, Message)> {
        Ok(())
    }
}

/// The file and what is known to stand in it.
#[derive(Debug)]
pub(super) struct NamesFile<T> {
    folder: PathBuf,
    saved: All<T>,
}

impl<T: Kept> NamesFile<T> {
    pub fn new(folder: PathBuf) -> Self {
        let saved = All::default();
        Self { folder, saved }
    }

    /// Reads the file. If it cannot be read, those that are known stay, closed.
    pub fn read(&mut self) -> (All<T>, Vec<Problem>) {
        let found = match text(&self.folder.join(T::FILE)) {
            Ok(Some(text)) => read(&text),
            Ok(None) => {
                // The next time it is written.
                self.saved = All::default();
                return (All::new(T::first()), Vec::new());
            }
            Err(error) => Err(Problem::failed(T::FILE, &error).into()),
        };
        let mut problems = match found {
            Ok((all, problems)) if problems.is_empty() || !T::IS_WHOLE => {
                self.saved = all.clone();
                return (all, problems);
            }
            Ok((_, problems)) => problems,
            Err(problem) => vec![*problem],
        };
        self.saved.is_closed = true;
        let closed = Message::new(T::CLOSED).arg(versions::FOLDER);
        problems.push(Problem::of(T::FILE, closed));
        (self.saved.clone(), problems)
    }

    /// Writes what has changed, and nothing if nothing has.
    pub fn save(&mut self, now: &All<T>) -> io::Result<()> {
        let is_same = |one: &Arc<T>, other: &Arc<T>| Arc::ptr_eq(one, other) || one == other;
        let (old, new) = (self.saved.all(), now.all());
        if old.len() == new.len() && old.iter().zip(new).all(|(one, other)| is_same(one, other)) {
            return Ok(());
        }
        if self.saved.is_closed {
            return Err(ErrorKind::InvalidData.into());
        }
        let path = self.folder.join(T::FILE);
        let before = text(&path)?;
        let wrong = |error| io::Error::new(ErrorKind::InvalidData, error);
        let mut file: DocumentMut = before
            .as_deref()
            .unwrap_or(T::HEAD)
            .parse()
            .map_err(wrong)?;
        let table = table_in(file.as_table_mut(), T::TABLE);
        for gone in old.iter().filter(|one| now.find(one.name()).is_none()) {
            remove(table, gone.name());
        }
        for one in new {
            let known = self.saved.find(one.name());
            // Without the file everything has to be written.
            if known != Some(one) || before.is_none() {
                remove(table, one.name());
                let own = table_in(table, one.name());
                one.write(&mut |name, value| drop(own.insert(name, value)));
            }
        }
        if let Some(before) = &before {
            versions::keep(&self.folder, T::FILE, before)?;
        }
        put(&path, before.as_deref(), &file.to_string())?;
        self.saved = now.clone();
        Ok(())
    }
}

/// These as they stand in their file, for another file of ours.
pub(crate) fn names_to_text<T: Kept>(all: &[Arc<T>]) -> String {
    let mut file = DocumentMut::new();
    let table = table_in(file.as_table_mut(), T::TABLE);
    for one in all {
        let own = table_in(table, one.name());
        one.write(&mut |name, value| drop(own.insert(name, value)));
    }
    file.to_string()
}

/// The way back; `None` if one of them cannot be read.
pub(crate) fn names_from_text<T: Kept>(text: &str) -> Option<All<T>> {
    let (all, problems) = read(text).ok()?;
    problems.is_empty().then_some(all)
}

/// Takes out the table with this name, in any case.
fn remove(table: &mut dyn TableLike, name: &str) {
    let names = table.iter().map(|(name, _)| name.to_owned());
    let same: Vec<_> = names
        .filter(|own| own.to_lowercase() == name.to_lowercase())
        .collect();
    for own in same {
        table.remove(&own);
    }
}

fn read<T: Kept>(text: &str) -> Result<(All<T>, Vec<Problem>), Box<Problem>> {
    let problem = |item: Option<&Item>, key: &str, what| Problem {
        file: T::FILE.to_owned(),
        line: item.and_then(Item::span).map(|span| line_at(text, &span)),
        key: key.to_owned(),
        what,
    };
    let file = Document::parse(text).map_err(|error| {
        Box::new(Problem {
            file: T::FILE.to_owned(),
            line: error.span().map(|span| line_at(text, &span)),
            key: String::new(),
            what: Message::new("common.config.syntax").arg(error.message()),
        })
    })?;
    let mut problems = Vec::new();
    let mut found = Vec::new();
    let file: &Table = file.as_table();
    if let Some(item) = file.get("version")
        && item.as_integer().is_none_or(|version| version > VERSION)
    {
        let what = Message::new("world.file.newer").tone(Tone::Quiet);
        problems.push(problem(Some(item), "version", what));
    }
    let all = file.get(T::TABLE);
    let table = all.and_then(Item::as_table_like);
    if all.is_some() && table.is_none() {
        problems.push(problem(
            all,
            T::TABLE,
            Message::new("world.file.not-a-table"),
        ));
    }
    for (name, item) in table.into_iter().flat_map(TableLike::iter) {
        // One that is wrong stays in the file, without effect.
        match T::read(name, item) {
            Ok(one) => found.push(one),
            Err(what) => problems.push(problem(Some(item), &format!("{}.{name}", T::TABLE), what)),
        }
    }
    if let Err((name, what)) = T::check(&found) {
        let item = table.and_then(|table| table.get(name));
        problems.push(problem(item, &format!("{}.{name}", T::TABLE), what));
    }
    Ok((All::new(found), problems))
}
