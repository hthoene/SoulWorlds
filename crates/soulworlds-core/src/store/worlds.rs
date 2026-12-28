//! `worlds.toml` as text: a table for each world, by its key, with what differs from the defaults.
//!
//! ```toml
//! [worlds.arena]
//! name = "Arena"
//! environment = "normal"
//! pvp = false
//!
//! [worlds.arena.spawning.monster]
//! exceptions = ["minecraft:zombie"]
//! ```

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use toml_edit::{Array, Document, DocumentMut, Item, Table, TableLike, Value};

use crate::name::Key;
use crate::world::property::{self, Beings, Form, Property, Spawn};
use crate::world::{Entry, Environment, Identity, NotMeta};

/// The name of the file.
pub const FILE: &str = "worlds.toml";

/// The newest format this version knows.
const VERSION: i64 = 1;
const VERSION_KEY: &str = "version";
const WORLDS: &str = "worlds";
const SPAWNING: &str = "spawning";
const META: &str = "meta";

/// How a new file begins.
const HEAD: &str = "\
# The worlds SoulWorlds knows, each with what differs from the defaults. Commands write here what
# they change. What you change here yourself counts after /worlds reload.

version = 1
";

/// What a file says.
#[derive(Debug)]
pub(super) struct Found {
    /// The worlds by key.
    pub entries: Vec<Arc<Entry>>,
    /// Values that are not applied, and what else an operator should know.
    pub problems: Vec<Problem>,
}

/// What is different about a world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// What it is called.
    pub name: Box<str>,
    /// What has changed about it.
    pub what: What,
}

/// See [`Change`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// It is new.
    New,
    /// It is no longer there.
    Gone,
    /// These lines of its table are different, such as `pvp` or `spawning.monster.spawn`.
    Lines(Vec<String>),
}

/// A world before and after a change; `None` where it is not there.
type Pair<'a> = (Option<&'a Arc<Entry>>, Option<&'a Arc<Entry>>);

/// The worlds that differ between two lists, both by key.
pub(super) fn differences<'a>(from: &'a [Arc<Entry>], to: &'a [Arc<Entry>]) -> Vec<Pair<'a>> {
    let mut pairs = Vec::new();
    let (mut from, mut to) = (from.iter().peekable(), to.iter().peekable());
    loop {
        let order = match (from.peek(), to.peek()) {
            (None, None) => return pairs,
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (Some(before), Some(after)) => before.key.cmp(&after.key),
        };
        let pair = (
            order.is_le().then(|| from.next()).flatten(),
            order.is_ge().then(|| to.next()).flatten(),
        );
        // Most worlds are still the same memory.
        let is_same = matches!(pair, (Some(before), Some(after))
            if Arc::ptr_eq(before, after) || before == after);
        if !is_same {
            pairs.push(pair);
        }
    }
}

/// What a pair is told as.
pub(super) fn told((before, after): Pair<'_>) -> Option<Change> {
    let name = after.or(before)?.name.clone();
    let what = match (before, after) {
        (None, _) => What::New,
        (_, None) => What::Gone,
        (Some(before), Some(after)) => {
            let (before, after) = (lines(before), lines(after));
            let gone = before
                .iter()
                .filter(|line| find(&after, &line.path).is_none());
            let changed = after.iter().filter(|line| {
                find(&before, &line.path).is_none_or(|before| !before.is_same(line))
            });
            What::Lines(
                changed
                    .chain(gone)
                    .map(|line| line.path.join("."))
                    .collect(),
            )
        }
    };
    Some(Change { name, what })
}

/// A line in the table of a world.
struct Line {
    /// The tables it stands in, and its name.
    path: Vec<String>,
    value: Value,
    /// Whether it need not stand there.
    is_default: bool,
}

impl Line {
    fn new(path: &[&str], value: impl Into<Value>) -> Self {
        Self {
            path: path.iter().map(|&part| part.to_owned()).collect(),
            value: value.into(),
            is_default: false,
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        self.value.to_string() == other.value.to_string()
    }
}

fn find<'a>(lines: &'a [Line], path: &[String]) -> Option<&'a Line> {
    lines.iter().find(|line| line.path == path)
}

/// Everything about a world as lines, also what is at its default.
fn lines(entry: &Entry) -> Vec<Line> {
    let mut lines = Vec::new();
    if entry.name != usual_name(&entry.key) {
        lines.push(Line::new(&["name"], &*entry.name));
    }
    lines.push(Line::new(&["environment"], entry.environment.word()));
    if let Some(identity) = entry.identity {
        lines.push(Line::new(&["identity"], identity.to_string()));
    }
    if let Some(made) = entry.made.and_then(|made| i64::try_from(made).ok()) {
        lines.push(Line::new(&["made"], made));
    }
    if !entry.generator.is_empty() {
        lines.push(Line::new(&["generator"], &*entry.generator));
    }
    if !entry.generator_settings.is_empty() {
        lines.push(Line::new(
            &["generator-settings"],
            &*entry.generator_settings,
        ));
    }
    if let Some(seed) = entry.seed {
        lines.push(Line::new(&["seed"], seed));
    }
    if !entry.has_structures {
        lines.push(Line::new(&["structures"], false));
    }
    for property in property::all() {
        lines.push(line_of(property, &entry.properties, &[]));
    }
    for (beings, spawn) in entry.properties.spawning.iter() {
        for property in Spawn::PROPERTIES {
            lines.push(line_of(property, spawn, &[SPAWNING, beings.word()]));
        }
    }
    for (key, text) in entry.meta.iter() {
        lines.push(Line::new(&[META, key], text));
    }
    lines
}

fn line_of<T>(property: &Property<T>, of: &T, below: &[&str]) -> Line {
    let name = property.name();
    let mut path = below.to_vec();
    path.push(&name);
    Line {
        is_default: property.is_default(of),
        ..Line::new(&path, value_of(property, of))
    }
}

/// A property as it stands in a file.
pub(super) fn value_of<T>(property: &Property<T>, of: &T) -> Value {
    let text = property.get(of);
    match property.form {
        Form::Text => text.into(),
        Form::Plain => {
            let whole = text.parse::<i64>().map(Value::from);
            let decimal = || text.parse::<f64>().map(Value::from);
            let switch = || text.parse::<bool>().map(Value::from);
            let plain = whole.or_else(|_| decimal()).or_else(|_| switch());
            plain.unwrap_or_else(|_| text.as_str().into())
        }
        Form::List => {
            let values = text.split(',').filter(|value| !value.is_empty());
            values.collect::<Array>().into()
        }
    }
}

/// What a world is called if its table has no name.
fn usual_name(key: &Key) -> Box<str> {
    match key.namespace() {
        "minecraft" => key.path().into(),
        space => format!("{space}_{}", key.path()).into(),
    }
}

/// Brings changes into the text of a file; `None` stands for a file that is not there. What has not
/// changed stays as it is. If the text is no TOML, answers what is wrong.
pub(super) fn write(text: Option<&str>, changes: &[Pair<'_>]) -> Result<String, String> {
    let file = text.unwrap_or(HEAD);
    let mut file: DocumentMut = file.parse().map_err(|error: toml_edit::TomlError| {
        let line = error.span().map_or(1, |span| line_at(file, &span));
        format!("line {line}: {}", error.message())
    })?;
    let worlds = table_in(file.as_table_mut(), WORLDS);
    for (before, after) in changes {
        let Some(key) = after.or(*before).map(|entry| &entry.key) else {
            continue;
        };
        let own = worlds
            .iter()
            .find(|(name, _)| Key::parse(name).as_ref() == Some(key));
        let own = own.map(|(name, _)| name.to_owned());
        let Some(after) = after else {
            if let Some(own) = own {
                worlds.remove(&own);
            }
            continue;
        };
        // A table somebody has taken out meanwhile is written as a whole.
        let before = before.filter(|_| own.is_some());
        let world = table_in(worlds, own.as_deref().unwrap_or(key.short()));
        write_world(world, before.map(|entry| &**entry), after);
    }
    Ok(file.to_string())
}

fn write_world(world: &mut dyn TableLike, before: Option<&Entry>, after: &Entry) {
    let before = before.map(lines).unwrap_or_default();
    let after = lines(after);
    for line in &before {
        if find(&after, &line.path).is_none()
            && let Some((name, tables)) = line.path.split_last()
            && let Some(table) = existing(world, tables)
        {
            table.remove(name);
        }
    }
    for line in &after {
        if find(&before, &line.path).is_some_and(|before| before.is_same(line)) {
            continue;
        }
        let Some((name, tables)) = line.path.split_last() else {
            continue;
        };
        let is_there = existing(world, tables).is_some_and(|table| table.contains_key(name));
        if line.is_default && !is_there {
            continue;
        }
        let table = tables_in(world, tables);
        let mut value = line.value.clone();
        // The comment behind the old value stays.
        if let Some(old) = table.get(name).and_then(Item::as_value) {
            *value.decor_mut() = old.decor().clone();
        }
        match table.get_mut(name) {
            Some(item) => *item = Item::Value(value),
            None => {
                table.insert(name, Item::Value(value));
            }
        }
    }
}

/// The table at a path, if it is there.
fn existing<'a>(table: &'a mut dyn TableLike, path: &[String]) -> Option<&'a mut dyn TableLike> {
    path.iter().try_fold(table, |table, name| {
        table.get_mut(name).and_then(Item::as_table_like_mut)
    })
}

/// The table at a path; made if there is none.
fn tables_in<'a>(table: &'a mut dyn TableLike, path: &[String]) -> &'a mut dyn TableLike {
    path.iter().fold(table, |table, name| table_in(table, name))
}

/// The table with this name; made if there is none.
pub(super) fn table_in<'a>(table: &'a mut dyn TableLike, name: &str) -> &'a mut dyn TableLike {
    if table.get(name).is_none_or(|item| !item.is_table_like()) {
        let mut new = Table::new();
        // Its header stands there only if it has values of its own.
        new.set_implicit(true);
        table.insert(name, Item::Table(new));
    }
    #[allow(clippy::expect_used, reason = "a table was put there just before")]
    table
        .get_mut(name)
        .and_then(Item::as_table_like_mut)
        .expect("a table")
}

/// The number of the line a span begins in.
pub(super) fn line_at(text: &str, span: &Range<usize>) -> usize {
    let before = text.as_bytes().iter().take(span.start);
    before.filter(|&&byte| byte == b'\n').count() + 1
}

/// Reads the text of a file. An error means that nobody can say which worlds there are.
pub(super) fn read(text: &str) -> Result<Found, Vec<Problem>> {
    let mut reader = Reader {
        text,
        problems: Vec::new(),
        is_newer: false,
        is_damaged: false,
    };
    let file = match Document::parse(text) {
        Ok(file) => file,
        Err(error) => {
            let what = Message::new("common.config.syntax").arg(error.message());
            reader.problem(error.span().as_ref(), "", what);
            return Err(reader.problems);
        }
    };
    let mut entries = reader.file(file.as_table());
    if reader.is_damaged {
        return Err(reader.problems);
    }
    entries.sort_by(|one, other| one.key.cmp(&other.key));
    Ok(Found {
        entries: entries.into_iter().map(Arc::new).collect(),
        problems: reader.problems,
    })
}

/// A world alone as text, in the form of `worlds.toml`.
///
/// ```
/// use soulworlds_core::name::new_world;
/// use soulworlds_core::store::{entry_from_text, entry_to_text};
/// use soulworlds_core::world::{Entry, Environment};
///
/// let (name, key) = new_world("Arena").unwrap();
/// let entry = Entry::new(name, key, Environment::Normal);
/// let text = entry_to_text(&entry);
/// assert_eq!(text, "[worlds.arena]\nname = \"Arena\"\nenvironment = \"normal\"\n");
/// assert_eq!(entry_from_text(&text), Ok(entry));
/// ```
pub fn entry_to_text(entry: &Entry) -> String {
    let mut file = DocumentMut::new();
    let world = table_in(table_in(file.as_table_mut(), WORLDS), entry.key.short());
    write_world(world, None, entry);
    file.to_string()
}

/// Reads what [`entry_to_text`] has written. Here everything has to be right.
pub fn entry_from_text(text: &str) -> Result<Entry, Vec<Problem>> {
    let mut found = read(text)?;
    if let (Some(entry), [], []) = (found.entries.pop(), &*found.entries, &*found.problems) {
        return Ok(Arc::unwrap_or_clone(entry));
    }
    let what = Message::new("world.file.not-one");
    found.problems.push(Problem::of(FILE, what));
    Err(found.problems)
}

struct Reader<'a> {
    text: &'a str,
    problems: Vec<Problem>,
    /// Whether a later version has written the file. What is not known here is known there.
    is_newer: bool,
    is_damaged: bool,
}

impl Reader<'_> {
    fn problem(&mut self, span: Option<&Range<usize>>, key: &str, what: Message) {
        self.problems.push(Problem {
            file: FILE.to_owned(),
            line: span.map(|span| line_at(self.text, span)),
            key: key.to_owned(),
            what,
        });
    }

    /// Something without which a world cannot be told from others.
    fn damage(&mut self, item: &Item, key: &str, what: Message) {
        self.is_damaged = true;
        self.problem(item.span().as_ref(), key, what);
    }

    fn unknown(&mut self, item: &Item, key: &str) {
        if !self.is_newer {
            let what = Message::new("common.config.unknown-key");
            self.problem(item.span().as_ref(), key, what);
        }
    }

    fn file(&mut self, file: &Table) -> Vec<Entry> {
        if let Some(item) = file.get(VERSION_KEY) {
            match item.as_integer() {
                Some(version) if version > VERSION => {
                    self.is_newer = true;
                    let what = Message::new("world.file.newer").tone(Tone::Quiet);
                    self.problem(item.span().as_ref(), VERSION_KEY, what);
                }
                Some(1..) => {}
                _ => {
                    let what = Message::new("world.file.not-a-version");
                    self.damage(item, VERSION_KEY, what);
                }
            }
        }
        let mut entries = Vec::new();
        let mut known = HashSet::new();
        for (name, item) in file {
            match (name, item.as_table_like()) {
                (VERSION_KEY, _) => {}
                (WORLDS, Some(worlds)) => {
                    for (name, item) in worlds.iter() {
                        let entry = self.world(name, item);
                        if let Some(entry) = entry {
                            if known.insert(entry.key.clone()) {
                                entries.push(entry);
                            } else {
                                let key = format!("{WORLDS}.{name}");
                                self.damage(item, &key, Message::new("world.file.twice"));
                            }
                        }
                    }
                }
                (WORLDS, None) => self.damage(item, WORLDS, Message::new("world.file.not-a-table")),
                _ => self.unknown(item, name),
            }
        }
        entries
    }

    fn world(&mut self, name: &str, item: &Item) -> Option<Entry> {
        let path = format!("{WORLDS}.{name}");
        let Some(key) = Key::parse(name) else {
            self.damage(item, &path, Message::new("world.file.not-a-key"));
            return None;
        };
        let Some(table) = item.as_table_like() else {
            self.damage(item, &path, Message::new("world.file.not-a-table"));
            return None;
        };
        let environment = table.get("environment");
        let word = environment.and_then(Item::as_str);
        let Some(environment) = word.and_then(Environment::parse) else {
            let words = Environment::ALL.map(|(word, _)| word).join(", ");
            let what = Message::new("common.not-in-list").arg(words);
            let key = format!("{path}.environment");
            self.damage(environment.unwrap_or(item), &key, what);
            return None;
        };
        let mut entry = Entry::new(usual_name(&key), key, environment);
        for (name, item) in table.iter() {
            let path = format!("{path}.{name}");
            match name {
                "environment" => {}
                SPAWNING => self.spawning(&mut entry, item, &path),
                META => self.meta(&mut entry, item, &path),
                _ => self.line(&mut entry, name, item, &path),
            }
        }
        Some(entry)
    }

    fn line(&mut self, entry: &mut Entry, name: &str, item: &Item, path: &str) {
        let one_line = |text: &str| {
            let is_right = !text.is_empty() && !text.contains(char::is_control);
            is_right.then(|| text.into())
        };
        let text = item.as_str();
        let is_right = match name {
            "name" => text.and_then(one_line).map(|name| entry.name = name),
            "generator" => text.and_then(one_line).map(|name| entry.generator = name),
            "generator-settings" => text
                .and_then(one_line)
                .map(|settings| entry.generator_settings = settings),
            "seed" => item.as_integer().map(|seed| entry.seed = Some(seed)),
            "made" => item
                .as_integer()
                .and_then(|made| u64::try_from(made).ok())
                .map(|made| entry.made = Some(made)),
            "structures" => item.as_bool().map(|has| entry.has_structures = has),
            "identity" => text
                .and_then(Identity::parse)
                .map(|identity| entry.identity = Some(identity)),
            _ => {
                match property::find(name) {
                    Some(property) => self.set(property, &mut entry.properties, item, path),
                    None => self.unknown(item, path),
                }
                return;
            }
        };
        if is_right.is_none() {
            let key = match name {
                "seed" => "world.file.not-a-seed",
                "made" => "world.file.not-a-time",
                "structures" => "common.config.not-switch",
                "identity" => "world.file.not-an-identity",
                _ => "common.config.not-text",
            };
            self.problem(item.span().as_ref(), path, Message::new(key));
        }
    }

    fn set<T>(&mut self, property: &Property<T>, of: &mut T, item: &Item, path: &str) {
        let set = match typed(item) {
            Some(text) => property.set(of, &text),
            None => Err(Message::new("world.file.not-a-value")),
        };
        if let Err(what) = set {
            self.problem(item.span().as_ref(), path, what);
        }
    }

    /// The tables below another one, each with its whole path.
    fn spawning(&mut self, entry: &mut Entry, item: &Item, path: &str) {
        let Some(kinds) = item.as_table_like() else {
            self.problem(
                item.span().as_ref(),
                path,
                Message::new("world.file.not-a-table"),
            );
            return;
        };
        for (word, item) in kinds.iter() {
            let path = format!("{path}.{word}");
            let (Some(beings), Some(table)) = (Beings::parse(word), item.as_table_like()) else {
                self.unknown(item, &path);
                continue;
            };
            for (name, item) in table.iter() {
                let path = format!("{path}.{name}");
                let mut all = Spawn::PROPERTIES.iter();
                match all.find(|property| property.is_called(name)) {
                    Some(property) => {
                        let spawn = &mut entry.properties.spawning[beings];
                        self.set(property, spawn, item, &path);
                    }
                    None => self.unknown(item, &path),
                }
            }
        }
    }

    fn meta(&mut self, entry: &mut Entry, item: &Item, path: &str) {
        let Some(texts) = item.as_table_like() else {
            self.problem(
                item.span().as_ref(),
                path,
                Message::new("world.file.not-a-table"),
            );
            return;
        };
        for (key, item) in texts.iter() {
            let set = match item.as_str() {
                Some(text) => entry.meta.set(key, text).map_err(NotMeta::message),
                None => Err(Message::new("common.config.not-text")),
            };
            if let Err(what) = set {
                self.problem(item.span().as_ref(), &format!("{path}.{key}"), what);
            }
        }
    }
}

/// A value as somebody would type it: a list with commas between its values.
pub(super) fn typed(item: &Item) -> Option<String> {
    let one = |value: &Value| match value {
        Value::String(text) => Some(text.value().clone()),
        Value::Integer(number) => Some(number.value().to_string()),
        Value::Float(number) => Some(number.value().to_string()),
        Value::Boolean(switch) => Some(switch.value().to_string()),
        Value::Datetime(_) | Value::Array(_) | Value::InlineTable(_) => None,
    };
    match item.as_value()? {
        Value::Array(list) => {
            // A comma in a value would make two of it.
            let whole = |value| one(value).filter(|text| !text.contains(','));
            let list: Option<Vec<_>> = list.iter().map(whole).collect();
            Some(list?.join(","))
        }
        value => one(value),
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Rng;

    use super::*;
    use crate::world::property::{Rate, Visit};

    const TEXT: &str = r#"# My worlds.
version = 1

# For the games.
[worlds.arena]
name = "Arena"
environment = "normal" # with a sky
identity = "01234567-89ab-cdef-0011-223344556677"
seed = -5
structures = false
pvp = false   # no fights
world-blacklist = [ "lobby", 'mine' ]
load-on-visit = true

[worlds.arena.spawning.monster]
exceptions = ["zombie"]
tick-rate = 40

[worlds.arena.meta]
owner = "Kim"

[worlds."sky:islands"]
environment = "the_end"
scale = 2.5
"#;

    fn entries(text: &str) -> Vec<Arc<Entry>> {
        let found = read(text).unwrap();
        assert_eq!(found.problems, []);
        found.entries
    }

    /// Changes worlds of a text by hand and brings that into the text.
    fn changed(text: &str, change: impl FnOnce(&mut Vec<Arc<Entry>>)) -> String {
        let before = read(text).unwrap().entries;
        let mut after = before.clone();
        change(&mut after);
        let new = write(Some(text), &differences(&before, &after)).unwrap();
        assert_eq!(read(&new).unwrap().entries, after, "{new}");
        new
    }

    #[test]
    fn a_file_is_read() {
        let all = entries(TEXT);
        let (arena, islands) = (&all[0], &all[1]);
        assert_eq!(
            (&*arena.name, arena.key.as_str()),
            ("Arena", "minecraft:arena")
        );
        assert_eq!((arena.seed, arena.has_structures), (Some(-5), false));
        assert_eq!(
            arena.identity,
            Identity::parse("0123456789abcdef0011223344556677")
        );
        assert!(!arena.properties.play.pvp && arena.properties.play.hunger);
        assert_eq!(arena.properties.loading.load_on_visit, Visit::Yes);
        assert_eq!(
            *arena.properties.access.world_blacklist,
            ["lobby".into(), "mine".into()]
        );
        let monsters = &arena.properties.spawning[Beings::Monster];
        assert_eq!(*monsters.exceptions, ["minecraft:zombie".into()]);
        assert_eq!(monsters.tick_rate, Rate::Number(40));
        assert_eq!(arena.meta.get("owner"), Some("Kim"));
        assert_eq!(
            (&*islands.name, islands.environment),
            ("sky_islands", Environment::End)
        );
        assert_eq!(islands.properties.travel.scale, Some(2.5));
    }

    #[test]
    fn a_change_touches_only_its_line() {
        let same = changed(TEXT, |_| ());
        assert_eq!(same, TEXT);
        let new = changed(TEXT, |all| {
            let arena = Arc::make_mut(&mut all[0]);
            arena.properties.play.pvp = true;
            arena.properties.play.hunger = false;
            arena.properties.spawning[Beings::Monster].tick_rate = Rate::Unset;
            arena.meta.remove("owner");
        });
        let expected = TEXT
            .replace("pvp = false ", "pvp = true ")
            .replace(
                "load-on-visit = true\n",
                "load-on-visit = true\nhunger = false\n",
            )
            .replace("tick-rate = 40", "tick-rate = \"@unset\"")
            .replace("owner = \"Kim\"\n", "");
        assert_eq!(new, expected);
    }

    #[test]
    fn worlds_come_and_go_as_whole_tables() {
        let new = changed(TEXT, |all| {
            all.remove(0);
        });
        assert!(new.starts_with("# My worlds.\nversion = 1\n"), "{new}");
        assert!(
            !new.contains("arena") && new.ends_with("scale = 2.5\n"),
            "{new}"
        );

        let key = Key::parse("cave").unwrap();
        let mut cave = Entry::new("Cave", key, Environment::Nether);
        cave.properties.spawning[Beings::Animal].spawn = false;
        assert_eq!(cave.meta.set("a.b", "\"x\""), Ok(()));
        let cave = Arc::new(cave);
        let expected = "\n[worlds.cave]\nname = \"Cave\"\nenvironment = \"nether\"\n\n\
                        [worlds.cave.spawning.animal]\nspawn = false\n\n\
                        [worlds.cave.meta]\n\"a.b\" = '\"x\"'\n";
        let first = write(None, &[(None, Some(&cave))]).unwrap();
        assert_eq!(first, format!("{HEAD}{expected}"));
        assert_eq!(entries(&first), [Arc::clone(&cave)]);
        assert_eq!(entry_from_text(&entry_to_text(&cave)).as_ref(), Ok(&*cave));
        let more = changed(TEXT, |all| all.insert(1, Arc::clone(&cave)));
        assert_eq!(more, format!("{TEXT}{expected}"));
    }

    #[test]
    fn what_is_not_understood_is_named_and_stays() {
        let text = "[worlds.arena]\nenvironment = 'normal'\npvp = 'maybe'\nwings = 3\n\
                    hunger = {}\n[worlds.arena.spawning]\ndragon = {}\nmisc = { spawn = 5 }\n\
                    [other]\n";
        let found = read(text).unwrap();
        let named: Vec<_> = found.problems.iter().map(|p| (p.line, &*p.key)).collect();
        assert_eq!(
            named,
            [
                (Some(3), "worlds.arena.pvp"),
                (Some(4), "worlds.arena.wings"),
                (Some(5), "worlds.arena.hunger"),
                (Some(7), "worlds.arena.spawning.dragon"),
                (Some(8), "worlds.arena.spawning.misc.spawn"),
                (Some(9), "other"),
            ]
        );
        let new = changed(text, |all| Arc::make_mut(&mut all[0]).seed = Some(1));
        assert_eq!(
            new,
            text.replace("hunger = {}\n", "hunger = {}\nseed = 1\n")
        );

        // A later version knows what it means.
        let found = read(&format!("version = 2\n{}", text.replace("'maybe'", "true"))).unwrap();
        let notices: Vec<_> = found.problems.iter().map(Problem::is_notice).collect();
        assert_eq!(notices, [true, false, false]);
    }

    #[test]
    fn a_file_whose_worlds_are_in_doubt_is_damaged() {
        for (text, line) in [
            ("[worlds.arena\n", 1),
            ("version = 'one'\n", 1),
            ("version = 0\n", 1),
            ("worlds = 5\n", 1),
            ("[worlds]\narena = 5\n", 2),
            ("[worlds.\"two words\"]\nenvironment = 'normal'\n", 1),
            ("\n[worlds.arena]\n", 2),
            ("[worlds.arena]\nenvironment = 'moon'\n", 2),
            (
                "[worlds]\na = { environment = 'normal' }\nA = { environment = 'normal' }\n",
                3,
            ),
        ] {
            let problems = read(text).map(|_| ()).unwrap_err();
            assert_eq!(problems.len(), 1, "{text}");
            assert_eq!(problems[0].line, Some(line), "{text}");
        }
        assert!(
            write(Some("[worlds.arena"), &[])
                .unwrap_err()
                .starts_with("line 1: ")
        );
        assert_eq!(entries(""), []);
        for text in ["", TEXT, "[worlds.a]\nenvironment = 'normal'\npvp = 3\n"] {
            assert!(entry_from_text(text).is_err());
        }
    }

    #[test]
    fn differences_are_told_by_their_lines() {
        let before = entries(TEXT);
        let mut after = before.clone();
        let arena = Arc::make_mut(&mut after[0]);
        arena.properties.play.pvp = true;
        arena.meta.remove("owner");
        arena.identity = None;
        after.remove(1);
        let new = Entry::new("Z", Key::parse("z").unwrap(), Environment::Normal);
        after.push(Arc::new(new));
        let told: Vec<_> = differences(&before, &after)
            .into_iter()
            .filter_map(told)
            .collect();
        let change = |name: &str, what| Change {
            name: name.into(),
            what,
        };
        let lines = ["pvp", "identity", "meta.owner"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(
            told,
            [
                change("Arena", What::Lines(lines)),
                change("Z", What::New),
                change("sky_islands", What::Gone),
            ]
        );
        // Tables written on one line are changed as well.
        let text = "worlds = { a = { environment = 'normal' } }\n";
        let new = changed(text, |all| {
            Arc::make_mut(&mut all[0]).properties.spawning[Beings::Misc].spawn = false;
        });
        assert!(
            new.starts_with("worlds = {") && new.contains("misc"),
            "{new}"
        );
    }

    #[test]
    fn damaged_files_do_no_harm() {
        let mut random = Rng::new(11);
        for _ in 0..2000 {
            let mut text = TEXT.as_bytes().to_vec();
            for _ in 0..=random.below(3) {
                let at = random.below(u32::try_from(text.len()).unwrap()) as usize;
                match random.below(3) {
                    0 => text.truncate(at),
                    1 => drop(text.remove(at)),
                    _ => text[at] = *random.pick(b"\"'[]{}=.,#\n a1-").unwrap(),
                }
                if text.is_empty() {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&text);
            if let Ok(found) = read(&text) {
                assert!(write(Some(&text), &differences(&found.entries, &[])).is_ok());
            }
        }
    }
}
