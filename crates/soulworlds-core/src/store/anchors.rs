//! `anchors.toml`: a table for each place with a name.
//!
//! ```toml
//! [anchors.hub]
//! world = "arena"
//! at = [10.5, 64.0, -3.5]
//! pitch = 0.0
//! yaw = 90.0
//! ```

use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use toml_edit::{Array, Document, DocumentMut, Item, Table, TableLike};

use super::known::{put, text};
use super::versions;
use super::worlds::{line_at, table_in};
use crate::anchor::{Anchor, Anchors, check_name};
use crate::destination::Place;
use crate::name::Key;
use crate::world::Identity;

/// The name of the file.
pub const FILE: &str = "anchors.toml";

/// The newest format this version knows.
const VERSION: i64 = 1;
const ANCHORS: &str = "anchors";

const HEAD: &str = "\
# Places with names, for destinations such as a:hub. /worlds anchor writes here. What you change here
# yourself counts after /worlds reload.

version = 1
";

/// The file and what is known to stand in it.
#[derive(Debug)]
pub(super) struct AnchorsFile {
    folder: PathBuf,
    saved: Anchors,
}

impl AnchorsFile {
    pub fn new(folder: PathBuf) -> Self {
        let saved = Anchors::default();
        Self { folder, saved }
    }

    /// Reads the file. If it cannot be read, those that are known stay, closed.
    pub fn read(&mut self) -> (Anchors, Vec<Problem>) {
        let found = match text(&self.folder.join(FILE)) {
            Ok(text) => read(&text.unwrap_or_default()),
            Err(error) => Err(Problem::failed(FILE, &error).into()),
        };
        match found {
            Ok((anchors, problems)) => {
                self.saved = anchors.clone();
                (anchors, problems)
            }
            Err(problem) => {
                self.saved.is_closed = true;
                let closed = Message::new("travel.file.closed").arg(versions::FOLDER);
                (
                    self.saved.clone(),
                    vec![*problem, Problem::of(FILE, closed)],
                )
            }
        }
    }

    /// Writes what has changed, and nothing if nothing has.
    pub fn save(&mut self, now: &Anchors) -> io::Result<()> {
        let is_same =
            |one: &Arc<Anchor>, other: &Arc<Anchor>| Arc::ptr_eq(one, other) || one == other;
        let (old, new) = (self.saved.all(), now.all());
        if old.len() == new.len() && old.iter().zip(new).all(|(one, other)| is_same(one, other)) {
            return Ok(());
        }
        if self.saved.is_closed {
            return Err(ErrorKind::InvalidData.into());
        }
        let path = self.folder.join(FILE);
        let before = text(&path)?;
        let wrong = |error| io::Error::new(ErrorKind::InvalidData, error);
        let mut file: DocumentMut = before.as_deref().unwrap_or(HEAD).parse().map_err(wrong)?;
        let table = table_in(file.as_table_mut(), ANCHORS);
        for gone in old.iter().filter(|anchor| now.find(&anchor.name).is_none()) {
            remove(table, &gone.name);
        }
        for anchor in new {
            let known = self.saved.find(&anchor.name);
            // Without the file everything has to be written.
            if known != Some(anchor) || before.is_none() {
                remove(table, &anchor.name);
                write(table_in(table, &anchor.name), anchor);
            }
        }
        if let Some(before) = &before {
            versions::keep(&self.folder, FILE, before)?;
        }
        put(&path, before.as_deref(), &file.to_string())?;
        self.saved = now.clone();
        Ok(())
    }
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

fn write(table: &mut dyn TableLike, anchor: &Anchor) {
    let Place {
        world,
        at,
        pitch,
        yaw,
    } = &anchor.place;
    let mut set = |name: &str, value: Item| drop(table.insert(name, value));
    set("world", toml_edit::value(world.short()));
    if let Some(identity) = anchor.identity {
        set("identity", toml_edit::value(identity.to_string()));
    }
    set(
        "at",
        toml_edit::value(at.iter().copied().collect::<Array>()),
    );
    set("pitch", toml_edit::value(f64::from(*pitch)));
    set("yaw", toml_edit::value(f64::from(*yaw)));
}

fn read(text: &str) -> Result<(Anchors, Vec<Problem>), Box<Problem>> {
    let problem = |item: Option<&Item>, key: &str, what| Problem {
        file: FILE.to_owned(),
        line: item.and_then(Item::span).map(|span| line_at(text, &span)),
        key: key.to_owned(),
        what,
    };
    let file = Document::parse(text).map_err(|error| {
        Box::new(Problem {
            file: FILE.to_owned(),
            line: error.span().map(|span| line_at(text, &span)),
            key: String::new(),
            what: Message::new("common.config.syntax").arg(error.message()),
        })
    })?;
    let mut problems = Vec::new();
    let mut anchors = Vec::new();
    let file: &Table = file.as_table();
    if let Some(item) = file.get("version")
        && item.as_integer().is_none_or(|version| version > VERSION)
    {
        let what = Message::new("world.file.newer").tone(Tone::Quiet);
        problems.push(problem(Some(item), "version", what));
    }
    let all = file.get(ANCHORS);
    let table = all.and_then(Item::as_table_like);
    if all.is_some() && table.is_none() {
        problems.push(problem(
            all,
            ANCHORS,
            Message::new("world.file.not-a-table"),
        ));
    }
    for (name, item) in table.into_iter().flat_map(TableLike::iter) {
        // One that is wrong stays in the file, and nobody gets there.
        match check_name(name).and_then(|()| anchor(name, item)) {
            Ok(anchor) => anchors.push(anchor),
            Err(what) => problems.push(problem(Some(item), &format!("{ANCHORS}.{name}"), what)),
        }
    }
    Ok((Anchors::new(anchors), problems))
}

fn anchor(name: &str, item: &Item) -> Result<Anchor, Message> {
    let get = |name: &str| item.as_table_like().and_then(|table| table.get(name));
    let number = |item: &Item| {
        let whole = item.as_integer().and_then(|n| i32::try_from(n).ok());
        item.as_float()
            .or(whole.map(f64::from))
            .filter(|n| n.is_finite())
    };
    #[allow(
        clippy::cast_possible_truncation,
        reason = "an angle needs no more digits"
    )]
    let angle = |name| get(name).and_then(number).unwrap_or(0.0) as f32;
    let at = get("at").and_then(Item::as_array).map(|array| {
        let numbers = array
            .iter()
            .map(|value| number(&Item::Value(value.clone())));
        numbers.collect::<Option<Vec<_>>>()
    });
    let at = at.flatten().and_then(|at| <[f64; 3]>::try_from(at).ok());
    let world = get("world").and_then(Item::as_str).and_then(Key::parse);
    let (Some(world), Some(at)) = (world, at) else {
        return Err(Message::new("travel.file.not-an-anchor"));
    };
    let identity = get("identity").and_then(Item::as_str);
    Ok(Anchor {
        name: name.into(),
        place: Place {
            world,
            at,
            pitch: angle("pitch"),
            yaw: angle("yaw"),
        },
        identity: identity.and_then(Identity::parse),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing::folder;

    use super::super::Known;
    use super::super::known::Files as _;
    use super::*;

    fn place(x: f64) -> Place {
        Place {
            world: Key::parse("sky:arena").unwrap(),
            at: [x, 64.0, -3.5],
            pitch: 10.0,
            yaw: -90.5,
        }
    }

    #[test]
    fn anchors_come_back_and_what_is_wrong_stays_in_the_file() {
        let folder = folder("anchors");
        let edited =
            "# mine\n[anchors.odd]\nworld = 5\n[anchors.Hub]\nworld = 'a'\nat = [1, 2, 3]\n";
        fs::write(folder.join(FILE), edited).unwrap();
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!((problems.len(), problems[0].line), (1, Some(2)));
        let hub = known.view().anchors.find("hub").cloned().unwrap();
        assert_eq!(
            (&*hub.name, hub.place.at, hub.place.yaw),
            ("Hub", [1.0, 2.0, 3.0], 0.0)
        );

        known.change(|view| {
            let anchor = Anchor::new("hub", place(0.1), view);
            view.anchors.set(anchor);
            let other = Anchor::new("b.c", place(-7.0), view);
            view.anchors.set(other);
        });
        known.save().unwrap();
        let written = fs::read_to_string(folder.join(FILE)).unwrap();
        assert!(
            written.starts_with("# mine") && written.contains("[anchors.odd]"),
            "{written}"
        );
        assert!(!written.contains("Hub"), "{written}");
        let (again, _) = Known::open(folder.clone(), ());
        assert_eq!(again.view().anchors.all(), known.view().anchors.all());
        assert_eq!(again.view().anchors.find("B.C").unwrap().place, place(-7.0));

        known.change(|view| view.anchors.take("HUB"));
        known.save().unwrap();
        again.reload();
        assert_eq!(again.view().anchors.all().len(), 1);
    }

    #[test]
    fn a_damaged_file_is_never_written() {
        let folder = folder("anchors-damaged");
        fs::write(folder.join(FILE), "[anchors").unwrap();
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems.len(), 2);
        let view = known.view();
        assert!(view.anchors.is_closed && !view.is_closed);
        known.change(|view| view.anchors.set(Anchor::new("a", place(1.0), view)));
        assert!(known.save().is_err());
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), "[anchors");
        fs::write(folder.join(FILE), "").unwrap();
        assert!(known.reload().worlds.is_empty() && !known.view().anchors.is_closed);
    }
}
