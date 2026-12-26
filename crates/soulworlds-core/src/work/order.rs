//! Work another plugin has ordered, or somebody on a page of a panel, and how it has ended.
//!
//! Which order an operation belongs to stands in its [`intent`](super::intent). How it has ended is
//! written into one file before the intent goes, so a crash never forgets both. The last ones of
//! each plugin stay there: the same order again begins nothing any more.

use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::folders::{self, Disk};
use soulkit::uuid;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

use super::Ending;
use super::place::Places;
use crate::fields::{Fields, NotRead};

/// So many of a plugin that are over are remembered.
const MOST: usize = 1024;

const ORDER: &str = "order";
const PLUGIN: &str = "order-plugin";
const WORK: &str = "order-work";
const WORLD: &str = "order-world";

/// Work somebody has ordered through a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    /// Its number, which that plugin has made up.
    pub id: u128,
    /// The id of the plugin.
    pub plugin: Box<str>,
    /// What shall be done, by the word of the command.
    pub work: Box<str>,
    /// The name of the world it is about.
    pub world: Box<str>,
}

impl Order {
    /// Whether it is the same one: the number of this plugin.
    pub fn is(&self, plugin: &str, id: u128) -> bool {
        self.id == id && *self.plugin == *plugin
    }

    pub(super) fn write(&self, into: &mut Fields) {
        into.put(ORDER, &uuid::write(self.id));
        into.put(PLUGIN, &self.plugin);
        into.put(WORK, &self.work);
        into.put(WORLD, &self.world);
    }

    /// `None` if nobody has ordered it.
    pub(super) fn read(fields: &Fields) -> Option<Self> {
        let text = |name| fields.text(name).ok();
        Some(Self {
            id: uuid::read(text(ORDER)?)?,
            plugin: text(PLUGIN)?.into(),
            work: text(WORK)?.into(),
            world: text(WORLD)?.into(),
        })
    }
}

/// How an order has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// As asked.
    Done,
    /// The world is there and known, but cannot be opened.
    Unopened,
    /// It has come to nothing.
    Failed,
}

impl How {
    const ALL: [(&'static str, Self); 3] = [
        ("done", Self::Done),
        ("unopened", Self::Unopened),
        ("failed", Self::Failed),
    ];

    /// Its word in the file.
    pub fn word(self) -> &'static str {
        Self::ALL[self as usize].0
    }
}

impl From<&Ending> for How {
    fn from(ending: &Ending) -> Self {
        match ending {
            Ending::Done => Self::Done,
            Ending::Unopened(_) => Self::Unopened,
            Ending::Failed(_) => Self::Failed,
        }
    }
}

/// An order that is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// The order.
    pub order: Arc<Order>,
    /// How it has ended.
    pub how: How,
    /// What went wrong, in English.
    pub why: Option<Box<str>>,
}

/// The orders that are over, as their file has them, oldest first.
#[derive(Clone, Debug, Default)]
pub struct Ends(Vec<Arc<Ended>>);

impl Ends {
    fn file(places: &Places) -> PathBuf {
        places.work().join("orders.toml")
    }

    /// Reads them at the start. What cannot be read is put aside. Touches files.
    pub fn read(disk: &dyn Disk, places: &Places) -> (Self, Vec<Problem>) {
        let path = Self::file(places);
        let name = || path.display().to_string();
        let text = match disk.read(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Default::default(),
            Err(error) => return (Self::default(), vec![Problem::failed(name(), &error)]),
        };
        let read = str::from_utf8(&text).ok().and_then(Self::from_text);
        if let Some(ends) = read {
            return (ends, Vec::new());
        }
        let mut problems = vec![Problem::of(name(), NotRead::Damaged.message())];
        if let Err(error) = disk.rename(&path, &path.with_extension("damaged")) {
            problems.push(Problem::failed(name(), &error));
        }
        (Self::default(), problems)
    }

    fn from_text(text: &str) -> Option<Self> {
        let document: DocumentMut = text.parse().ok()?;
        let Some(all) = document.get("ended") else {
            return Some(Self::default());
        };
        let one = |table: &Table| {
            let text = |name: &str| table.get(name).and_then(Item::as_str);
            let word = text("how")?;
            let how = How::ALL.iter().find(|(own, _)| *own == word)?.1;
            let order = Arc::new(Order {
                id: uuid::read(text("id")?)?,
                plugin: text("plugin")?.into(),
                work: text("work")?.into(),
                world: text("world")?.into(),
            });
            let why = text("why").map(Into::into);
            Some(Arc::new(Ended { order, how, why }))
        };
        let all = all.as_array_of_tables()?.iter().map(one);
        all.collect::<Option<_>>().map(Self)
    }

    fn to_text(&self) -> String {
        let mut all = ArrayOfTables::new();
        for ended in &self.0 {
            let mut table = Table::new();
            let mut put = |name: &str, text: &str| table[name] = Item::Value(text.into());
            put("id", &uuid::write(ended.order.id));
            put("plugin", &ended.order.plugin);
            put("work", &ended.order.work);
            put("world", &ended.order.world);
            put("how", ended.how.word());
            if let Some(why) = &ended.why {
                put("why", why);
            }
            all.push(table);
        }
        let mut document = DocumentMut::new();
        document["ended"] = Item::ArrayOfTables(all);
        document.to_string()
    }

    /// The order of this plugin with this number, if it is over.
    pub fn find(&self, plugin: &str, id: u128) -> Option<&Arc<Ended>> {
        let mut all = self.0.iter();
        all.find(|ended| ended.order.is(plugin, id))
    }

    /// These and one more, which replaces the same one. The oldest of its plugin goes if there are too
    /// many.
    #[must_use]
    pub fn with(&self, ended: Arc<Ended>) -> Self {
        let plugin = ended.order.plugin.clone();
        let mut all = self.0.clone();
        all.retain(|own| !own.order.is(&plugin, ended.order.id));
        let of_it = |own: &Arc<Ended>| own.order.plugin == plugin;
        if all.iter().filter(|own| of_it(own)).count() >= MOST
            && let Some(at) = all.iter().position(of_it)
        {
            all.remove(at);
        }
        all.push(ended);
        Self(all)
    }

    /// Writes them. When this answers, they are on the disk.
    pub fn write(&self, disk: &dyn Disk, places: &Places) -> io::Result<()> {
        folders::write(disk, &Self::file(places), self.to_text().as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Tree;

    use super::*;

    fn places() -> Places {
        Places {
            server: "".into(),
            level: "world".into(),
            own: "plugins/soulworlds".into(),
        }
    }

    fn ended(plugin: &str, id: u128) -> Arc<Ended> {
        let order = Arc::new(Order {
            id,
            plugin: plugin.into(),
            work: "clone".into(),
            world: "sky:\"Arena\"".into(),
        });
        let (how, why) = (How::Failed, Some("one\ntwo".into()));
        Arc::new(Ended { order, how, why })
    }

    #[test]
    fn ends_come_back_and_the_oldest_of_a_plugin_go() {
        let tree = Tree::new();
        let mut ends = Ends::default().with(ended("shop", 1));
        for id in 0..=MOST as u128 {
            ends = ends.with(ended("panel", id));
        }
        // The same one again is no other one.
        ends = ends.with(ended("panel", 5));
        ends.write(&tree, &places()).unwrap();
        let (read, problems) = Ends::read(&tree, &places());
        assert!(problems.is_empty() && read.0 == ends.0);
        assert_eq!(read.0.len(), MOST + 1);
        assert_eq!(read.find("shop", 1), Some(&ended("shop", 1)));
        assert!(read.find("panel", 0).is_none() && read.find("panel", 1).is_some());
    }

    #[test]
    fn a_damaged_file_is_put_aside() {
        let tree = Tree::new().file("plugins/soulworlds/work/orders.toml", "[[ended]]\nid = 5\n");
        let (read, problems) = Ends::read(&tree, &places());
        assert!(read.0.is_empty() && problems.len() == 1);
        assert!(tree.has("plugins/soulworlds/work/orders.damaged"));
    }
}
