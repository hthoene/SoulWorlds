//! `inventories/changes.toml`: the changes of sets that are noted for many players, the oldest first.
//!
//! ```toml
//! [[changes]]
//! number = 1766700000000
//! made = 1766700000
//! do = "clear"
//! of = ["group:0123456789abcdef"]
//! shares = ["all"]
//! ```
//!
//! A change counts once it is on the disk, so [`Changes::add`] waits for that.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use soulkit::files::{self, Problem};
use soulkit::message::Message;
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use super::known::text;
use crate::carried::changes::{Change, Sets, UNDO, What, Who};
use crate::group::{Mode, Owner, Shares};
use crate::world::Identity;

/// The folder below that of the plugin, and the file in it.
const FOLDER: &str = "inventories";
const FILE: &str = "changes.toml";
const HEAD: &str = "\
# Changes of what many players carry. Each player gets them once, when they are here. SoulWorlds writes
# this file; taking a change out means that those who have not been here since then never get it.

";

/// All changes, and the file they stand in.
#[derive(Debug)]
pub struct Changes {
    folder: PathBuf,
    all: Arc<[Arc<Change>]>,
    is_closed: bool,
}

impl Changes {
    /// Reads the file in the folder of the plugin. If it cannot be read, no change is done or noted
    /// until it is mended.
    pub fn open(folder: &Path) -> (Self, Vec<Problem>) {
        let folder = folder.join(FOLDER);
        let found = match text(&folder.join(FILE)) {
            Ok(Some(text)) => read(&text, &folder),
            Ok(None) => Ok(Vec::new()),
            Err(error) => Err(Message::text(error.to_string())),
        };
        let (all, problems) = match found {
            Ok(all) => (all, Vec::new()),
            Err(why) => {
                let closed = Message::new("inventory.changes.closed").arg(why);
                (Vec::new(), vec![Problem::of(name(), closed)])
            }
        };
        let changes = Self {
            folder,
            all: all.into(),
            is_closed: !problems.is_empty(),
        };
        (changes, problems)
    }

    /// All of them, by number.
    pub const fn all(&self) -> &Arc<[Arc<Change>]> {
        &self.all
    }

    /// The newest one that can still be taken back at this time.
    pub fn last(&self, now: u64) -> Option<&Arc<Change>> {
        let is_undone = |number: u64| self.all.iter().any(|one| one.what == What::Undo(number));
        let mut all = self.all.iter().rev();
        all.find(|one| {
            let is_open = now <= one.made.saturating_add(UNDO);
            is_open && !one.is_fixed && !matches!(one.what, What::Undo(_)) && !is_undone(one.number)
        })
    }

    /// Notes a change. When this returns, it is on the disk. Touches files.
    pub fn add(&mut self, who: Who, what: What, now: u64) -> io::Result<Arc<Change>> {
        self.note((who, what), false, now)
    }

    /// The same for one that belongs to a change of groups, so nobody can take it back alone.
    pub fn add_fixed(&mut self, what: What, now: u64) -> io::Result<Arc<Change>> {
        self.note((Who::All, what), true, now)
    }

    fn note(
        &mut self,
        (who, what): (Who, What),
        is_fixed: bool,
        now: u64,
    ) -> io::Result<Arc<Change>> {
        if self.is_closed {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let newest = self.all.last().map_or(0, |change| change.number);
        let change = Arc::new(Change {
            // So it is a higher one also if the file was lost.
            number: now.saturating_mul(1000).max(newest + 1),
            made: now,
            who,
            what,
            is_done: false,
            is_fixed,
        });
        if let What::Put(sets) = &change.what {
            files::write(&self.sets_file(change.number), &sets.to_bytes())?;
        }
        let mut all = self.all.to_vec();
        all.push(Arc::clone(&change));
        self.put(tidied(all, now))?;
        Ok(change)
    }

    /// Everybody a change concerns has it. Touches files.
    pub fn finish(&mut self, number: u64) -> io::Result<()> {
        let is_it = |one: &Arc<Change>| one.number == number && one.who != Who::All && !one.is_done;
        if !self.all.iter().any(is_it) {
            return Ok(());
        }
        let done = self.all.iter().map(|one| {
            if !is_it(one) {
                return Arc::clone(one);
            }
            let mut one = Change::clone(one);
            one.is_done = true;
            // The number stays, so that it can be taken back, but nobody needs the sets.
            if matches!(one.what, What::Put(_)) {
                one.what = What::Clear {
                    of: Some(Vec::new()),
                    shares: Shares::NONE,
                    modes: Vec::new(),
                };
            }
            Arc::new(one)
        });
        let done = done.collect();
        self.put(done)
    }

    fn put(&mut self, all: Vec<Arc<Change>>) -> io::Result<()> {
        let mut tables = ArrayOfTables::new();
        for change in &all {
            tables.push(write(change));
        }
        let mut file = DocumentMut::new();
        file.insert("changes", Item::ArrayOfTables(tables));
        files::write(&self.folder.join(FILE), format!("{HEAD}{file}").as_bytes())?;
        for old in &*self.all {
            let has_file =
                |one: &Arc<Change>| one.number == old.number && matches!(one.what, What::Put(_));
            if matches!(old.what, What::Put(_)) && !all.iter().any(has_file) {
                // Nobody asks for it any more.
                let _ = fs::remove_file(self.sets_file(old.number));
            }
        }
        self.all = all.into();
        Ok(())
    }

    fn sets_file(&self, number: u64) -> PathBuf {
        sets_file(&self.folder, number)
    }
}

fn name() -> String {
    format!("{FOLDER}/{FILE}")
}

fn sets_file(folder: &Path, number: u64) -> PathBuf {
    folder.join(format!("{number}.sets"))
}

/// Lets go of changes nobody needs any more: those that were taken back, for then nobody else gets
/// them, and those a later one makes meaningless.
fn tidied(all: Vec<Arc<Change>>, now: u64) -> Vec<Arc<Change>> {
    let is_old = |change: &Change| now > change.made.saturating_add(UNDO);
    let is_undone = |number: u64| all.iter().any(|one| one.what == What::Undo(number));
    let is_needless = |(at, change): (usize, &Arc<Change>)| {
        let later = all.get(at + 1..).unwrap_or_default();
        if !is_old(change) {
            return false;
        }
        if change.is_done {
            return true;
        }
        if matches!(change.what, What::Undo(_)) {
            return false;
        }
        if is_undone(change.number) {
            return true;
        }
        let What::Clear { of, shares, modes } = &change.what else {
            return false;
        };
        // Whoever gets the later one has nothing left of this one, unless it was read in between.
        for one in later {
            match &one.what {
                What::Clear {
                    of: wider,
                    shares: more,
                    modes: all,
                } if one.who == Who::All && is_old(one) && !is_undone(one.number) => {
                    let has_owners = wider.as_ref().is_none_or(|wider| {
                        let own = of.as_ref();
                        own.is_some_and(|own| own.iter().all(|one| wider.contains(one)))
                    });
                    let has_modes = all.is_empty()
                        || (!modes.is_empty() && modes.iter().all(|one| all.contains(one)));
                    if has_owners && has_modes && (*shares - *more).is_empty() {
                        return true;
                    }
                }
                What::Copy { .. } => return false,
                _ => {}
            }
        }
        false
    };
    let needless: Vec<_> = all.iter().enumerate().map(is_needless).collect();
    let kept = all.into_iter().zip(needless);
    kept.filter_map(|(change, is_needless)| (!is_needless).then_some(change))
        .collect()
}

fn owner_text(owner: Owner) -> String {
    match owner {
        Owner::World(Identity(number)) => format!("world:{number:032x}"),
        Owner::Group(number) => format!("group:{number:016x}"),
    }
}

fn read_owner(text: &str) -> Option<Owner> {
    let (kind, number) = text.split_once(':')?;
    let number = u128::from_str_radix(number, 16).ok()?;
    match kind {
        "world" => Some(Owner::World(Identity(number))),
        "group" => Some(Owner::Group(number.try_into().ok()?)),
        _ => None,
    }
}

fn whole(number: u64) -> Value {
    i64::try_from(number).unwrap_or(i64::MAX).into()
}

fn write(change: &Change) -> Table {
    let mut table = Table::new();
    let mut set = |key: &str, value: Value| drop(table.insert(key, Item::Value(value)));
    set("number", whole(change.number));
    set("made", whole(change.made));
    if let Who::These(players) = &change.who {
        let players = players.iter().map(|player| format!("{player:032x}"));
        set("players", Array::from_iter(players).into());
    }
    if change.is_done {
        set("done", true.into());
    }
    if change.is_fixed {
        set("fixed", true.into());
    }
    let owners = |all: &[Owner]| Array::from_iter(all.iter().map(|owner| owner_text(*owner)));
    let numbers = |modes: &[Mode]| Array::from_iter(modes.iter().map(|mode| i64::from(mode.0)));
    match &change.what {
        What::Clear { of, shares, modes } => {
            set("do", "clear".into());
            if let Some(of) = of {
                set("of", owners(of).into());
            }
            set("shares", Array::from_iter(shares.names()).into());
            if !modes.is_empty() {
                set("game-modes", numbers(modes).into());
            }
        }
        What::Copy { from, to, modes } => {
            set("do", "copy".into());
            set("from", owner_text(*from).into());
            let to = to.iter().map(|(owner, shares)| {
                let mut one = InlineTable::new();
                one.insert("of", owner_text(*owner).into());
                one.insert("shares", Array::from_iter(shares.names()).into());
                one
            });
            set("to", Array::from_iter(to).into());
            if !modes.is_empty() {
                set("game-modes", numbers(modes).into());
            }
        }
        What::Put(_) => set("do", "put".into()),
        What::Undo(number) => {
            set("do", "undo".into());
            set("undoes", whole(*number));
        }
    }
    table
}

fn read(text: &str, folder: &Path) -> Result<Vec<Arc<Change>>, Message> {
    let file: DocumentMut = text
        .parse()
        .map_err(|error: toml_edit::TomlError| Message::text(error.message()))?;
    let Some(item) = file.get("changes") else {
        return Ok(Vec::new());
    };
    let tables = item.as_array_of_tables();
    let tables = tables.ok_or_else(|| Message::new("inventory.changes.not-a-list"))?;
    let mut all = Vec::new();
    for (at, table) in tables.iter().enumerate() {
        let change = read_one(table, folder);
        let wrong = || Message::new("inventory.changes.wrong").arg(at + 1);
        all.push(Arc::new(change.ok_or_else(wrong)?));
    }
    all.sort_by_key(|change| change.number);
    Ok(all)
}

fn read_one(table: &dyn TableLike, folder: &Path) -> Option<Change> {
    let number = |key: &str| u64::try_from(table.get(key)?.as_integer()?).ok();
    let is = |key: &str| table.get(key).and_then(Item::as_bool).unwrap_or(false);
    let texts = |key: &str| -> Option<Vec<&str>> {
        let all = table.get(key)?.as_array()?;
        all.iter().map(Value::as_str).collect()
    };
    let shares = |texts: Vec<&str>| Shares::read(texts).ok();
    let who = if table.contains_key("players") {
        let players = texts("players")?.into_iter();
        let players = players.map(|player| u128::from_str_radix(player, 16).ok());
        Who::These(players.collect::<Option<_>>()?)
    } else {
        Who::All
    };
    let modes = match table.get("game-modes") {
        Some(modes) => {
            let modes = modes.as_array()?.iter();
            let modes = modes.map(|mode| u8::try_from(mode.as_integer()?).ok().map(Mode));
            modes.collect::<Option<_>>()?
        }
        None => Vec::new(),
    };
    let own = number("number")?;
    let what = match table.get("do")?.as_str()? {
        "clear" => What::Clear {
            of: if table.contains_key("of") {
                Some(
                    texts("of")?
                        .into_iter()
                        .map(read_owner)
                        .collect::<Option<_>>()?,
                )
            } else {
                None
            },
            shares: shares(texts("shares")?)?,
            modes,
        },
        "copy" => {
            let to = table.get("to")?.as_array()?.iter().map(|one| {
                let one = one.as_inline_table()?;
                let names = one.get("shares")?.as_array()?;
                let names = names.iter().map(Value::as_str).collect::<Option<_>>()?;
                Some((read_owner(one.get("of")?.as_str()?)?, shares(names)?))
            });
            What::Copy {
                from: read_owner(table.get("from")?.as_str()?)?,
                to: to.collect::<Option<_>>()?,
                modes,
            }
        }
        "put" => {
            let bytes = fs::read(sets_file(folder, own)).ok()?;
            What::Put(Arc::new(Sets::read(&bytes).ok()?))
        }
        "undo" => What::Undo(number("undoes")?),
        _ => return None,
    };
    Some(Change {
        number: own,
        made: number("made")?,
        who,
        what,
        is_done: is("done"),
        is_fixed: is("fixed"),
    })
}

#[cfg(test)]
mod tests {
    use soulkit::testing;

    use super::*;

    fn clear(of: Option<Vec<Owner>>, shares: &str) -> What {
        What::Clear {
            of,
            shares: Shares::read(shares.split(',')).unwrap(),
            modes: Vec::new(),
        }
    }

    #[test]
    fn changes_are_read_as_they_were_written() {
        let folder = testing::folder("changes");
        let (mut changes, problems) = Changes::open(&folder);
        assert_eq!(problems, []);
        let (world, group) = (Owner::World(Identity(7)), Owner::Group(9));
        let anna = Who::These(vec![1, u128::MAX]);
        changes.add(Who::All, clear(None, "all"), 100).unwrap();
        changes
            .add(anna.clone(), clear(Some(vec![world, group]), "xp"), 100)
            .unwrap();
        let copy = What::Copy {
            from: group,
            to: vec![(world, Shares::read(["inventory"]).unwrap())],
            modes: vec![Mode(0), Mode(1)],
        };
        let copied = changes.add(Who::All, copy.clone(), 101).unwrap();
        assert!(changes.add_fixed(copy, 101).unwrap().is_fixed);
        let put = changes.add(anna, What::Put(Arc::default()), 101).unwrap();
        assert_eq!(changes.last(101), Some(&put));
        changes.add(Who::All, What::Undo(put.number), 101).unwrap();
        assert_eq!(changes.last(101), Some(&copied));
        assert_eq!(changes.last(101 + UNDO + 1), None);

        let (again, problems) = Changes::open(&folder);
        assert_eq!(problems, []);
        assert_eq!(again.all(), changes.all());
        let numbers: Vec<_> = again.all().iter().map(|one| one.number).collect();
        assert!(
            numbers.is_sorted_by(|one, other| one < other),
            "{numbers:?}"
        );

        changes.finish(put.number).unwrap();
        assert!(!sets_file(&folder.join(FOLDER), put.number).exists());
        assert_eq!(changes.all().len(), 6);

        fs::write(folder.join(FOLDER).join(FILE), "[[changes]]\nnumber = 1\n").unwrap();
        let (mut damaged, problems) = Changes::open(&folder);
        assert_eq!(problems.len(), 1);
        assert!(damaged.add(Who::All, clear(None, "all"), 200).is_err());
    }

    #[test]
    fn what_nobody_needs_any_more_goes() {
        let folder = testing::folder("changes-old");
        let (mut changes, _) = Changes::open(&folder);
        let one = || Some(vec![Owner::Group(1)]);
        changes.add(Who::All, clear(one(), "xp"), 1).unwrap();
        changes.add(Who::All, clear(one(), "all"), 2).unwrap();
        let undone = changes.add(Who::All, clear(None, "all"), 3).unwrap();
        changes.add(Who::All, What::Undo(undone.number), 4).unwrap();
        assert_eq!(changes.all().len(), 4);
        let late = 10 + UNDO;
        changes
            .add(Who::All, clear(Some(Vec::new()), "xp"), late)
            .unwrap();
        let left: Vec<_> = changes.all().iter().map(|one| one.made).collect();
        assert_eq!(left, [2, 4, late]);
    }
}
