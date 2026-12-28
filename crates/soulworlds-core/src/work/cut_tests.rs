//! Cuts every operation off at every change of the disk, lets each of them fail, and lets the server
//! refuse. Whatever happens, afterwards there is either what was before or what was asked for.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use soulkit::folders::{self, Disk, Work};
use soulkit::message::Message;
use soulkit::testing::{Loss, Tree};

use super::keeping::RECORD;
use super::nbt::{self, Tag};
use super::order::{Ended, Ends, Order};
use super::start::{Arrival, arrive};
use super::*;
use crate::belongings::Belongings;
use crate::kept::Reason;
use crate::store::{entry_from_text, entry_to_text};
use crate::view::{Status, WorldNumber};
use crate::world::Identity;

const DELETED: &str = "plugins/soulworlds/deleted";
const TABLES: &str = "plugins/soulworlds/worlds.toml";
const DIMENSIONS: &str = "world/dimensions/minecraft";

/// What an operation is tried with.
pub(super) struct Case {
    pub name: &'static str,
    pub operation: fn() -> Box<dyn Operation>,
}

/// The world with this name as everybody finds it: `lobby` is loaded, `mine` is not, `copy` is a
/// copy of it and `found` a world from elsewhere, both of which nobody knows. `gone` was removed, and
/// `old` was deleted.
pub(super) fn entry(name: &str) -> Entry {
    let key = Key::parse(name).unwrap();
    let mut entry = Entry::new(name, key, Environment::Normal);
    let number = match name {
        "lobby" => 1,
        "mine" | "copy" => 2,
        "found" => 3,
        "gone" => 4,
        "old" => 5,
        _ => return entry,
    };
    entry.identity = Some(Identity(number));
    entry.seed = Some(7);
    entry.properties.play.pvp = false;
    entry
}

pub(super) fn key(name: &str) -> Key {
    Key::parse(name).unwrap()
}

/// The worlds that are kept: 5 is `old`, 6 is what `lobby` was once, and 7 is a copy of `mine`.
pub(super) fn kept(number: u64) -> Kept {
    let entry = match number {
        5 => entry("old"),
        6 => entry("lobby"),
        _ => Entry {
            identity: Some(Identity(2)),
            ..entry("former")
        },
    };
    Kept {
        number,
        reason: Reason::Deleted,
        entry,
        belongings: Belongings::default(),
        since: 1000 * number,
        bytes: 10,
        was_loaded: true,
        has_own_folder: false,
        is_damaged: false,
    }
}

fn places() -> Places {
    Places {
        server: "".into(),
        level: "world".into(),
        own: "plugins/soulworlds".into(),
    }
}

fn identity_file(Identity(number): Identity) -> Vec<u8> {
    let part = |at: u32| u32::try_from(number >> (96 - 32 * at) & 0xffff_ffff).unwrap();
    let numbers = (0..4).map(|at| part(at).cast_signed()).collect();
    let data = Tag::Group(vec![("uuid".into(), Tag::Numbers(numbers))]);
    nbt::write(&Tag::Group(vec![("data".into(), data)]))
}

fn settings_file(environment: Environment) -> Vec<u8> {
    let kind = match environment {
        Environment::Normal => "minecraft:overworld",
        Environment::Nether => "minecraft:the_nether",
        Environment::End => "minecraft:the_end",
    };
    let one = Tag::Group(vec![("type".into(), Tag::Text(kind.into()))]);
    let all = Tag::Group(vec![("minecraft:overworld".into(), one)]);
    let data = Tag::Group(vec![("dimensions".into(), all)]);
    nbt::write(&Tag::Group(vec![("data".into(), data)]))
}

fn tree() -> Tree {
    fill(Tree::new().folder("plugins/soulworlds"))
}

fn fill(mut tree: Tree) -> Tree {
    let there = ["lobby", "mine", "copy", "found", "gone"];
    let there = there.map(|name| (Path::new(DIMENSIONS).join(name), entry(name), name));
    let deleted = [5, 6, 7].map(|number| {
        let folder = Path::new(DELETED).join(number.to_string());
        (folder.join("world"), kept(number).entry, "kept")
    });
    for number in [5, 6, 7] {
        let record = Path::new(DELETED).join(number.to_string()).join(RECORD);
        tree = tree.file(record, kept(number).to_text());
    }
    for (folder, entry, name) in there.into_iter().chain(deleted) {
        let settings = settings_file(entry.environment);
        tree = tree
            .file(folder.join("level.dat"), "7")
            .file(folder.join("region/r.0.0.swr"), name)
            .file(folder.join("data/minecraft/game_rules.dat"), name)
            .file(folder.join("data/minecraft/world_border.dat"), name)
            .file(
                folder.join("data/minecraft/world_gen_settings.dat"),
                settings,
            )
            .file(
                folder.join("data/paper/metadata.dat"),
                identity_file(entry.identity.unwrap()),
            );
    }
    let gone = "plugins/soulworlds/work/removed/minecraft+gone.toml";
    let known = [entry("lobby"), entry("mine")];
    tree.file(gone, entry_to_text(&entry("gone")))
        .file(TABLES, known.map(|entry| entry_to_text(&entry)).join("\0"))
}

/// What the server does not do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    Nothing,
    OpenAtOnce,
    OpenLater,
    UnloadAtOnce,
    UnloadLater,
    /// Only the first time.
    UnloadOnce,
    CopyAtOnce,
    CopyLater,
    /// It cannot copy a loaded world at all.
    NoCopy,
}

/// When tables are written that nobody has asked to be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tables {
    AtTheEnd,
    WithEachChange,
}

/// A server on a tree.
struct Fake {
    tree: Tree,
    view: RefCell<Arc<View>>,
    loaded: RefCell<BTreeMap<Key, (WorldNumber, Identity)>>,
    opening: RefCell<Option<(Key, Opening)>>,
    leaving: RefCell<Option<Key>>,
    copying: RefCell<Option<(Key, Key)>>,
    copied: RefCell<Option<Result<(), String>>>,
    /// How fast the last copy may be, and how many ticks it takes besides.
    speed: Cell<u64>,
    copies_for: Cell<u32>,
    /// Whether between two looks at the clock seconds pass.
    is_slow: Cell<bool>,
    people: RefCell<Vec<Box<str>>>,
    are_stuck: Cell<bool>,
    is_needed: Cell<bool>,
    is_backing_up: Cell<bool>,
    refusal: Cell<Refusal>,
    /// How often it has kept a world only for a moment.
    kept: Cell<usize>,
    tables: Tables,
    opened: Cell<u32>,
    clock: Cell<u32>,
    drawn: Cell<u128>,
    room: Cell<u64>,
    is_sweeping: Cell<bool>,
    told: RefCell<Vec<Deed>>,
}

impl Fake {
    /// A server that has just started: it has read the tables and loaded nothing.
    fn start(tree: Tree, refusal: Refusal, tables: Tables) -> Self {
        let mut view = View::default();
        let text = String::from_utf8(tree.content(TABLES)).unwrap();
        for text in text.split('\0').filter(|text| !text.is_empty()) {
            view.put(entry_from_text(text).unwrap());
        }
        let places = places();
        let left = intent::left(&tree, &places).operations;
        let fake = Self {
            tree,
            view: RefCell::new(Arc::new(view)),
            loaded: RefCell::default(),
            opening: RefCell::default(),
            leaving: RefCell::default(),
            copying: RefCell::default(),
            copied: RefCell::default(),
            speed: Cell::new(0),
            copies_for: Cell::new(0),
            is_slow: Cell::new(false),
            people: RefCell::default(),
            are_stuck: Cell::new(false),
            is_needed: Cell::new(false),
            is_backing_up: Cell::new(false),
            refusal: Cell::new(refusal),
            kept: Cell::new(0),
            tables,
            opened: Cell::new(0),
            clock: Cell::new(0),
            drawn: Cell::new(0),
            room: Cell::new(1 << 40),
            is_sweeping: Cell::new(false),
            told: RefCell::default(),
        };
        let (kept, problems) = fake.around(&places).kept(&left);
        assert!(problems.is_empty(), "{problems:?}");
        Arc::make_mut(&mut fake.view.borrow_mut()).kept = kept;
        fake
    }

    /// The same some time later, when `lobby` is open.
    fn running(tree: Tree, refusal: Refusal, tables: Tables) -> Self {
        let fake = Self::start(tree, refusal, tables);
        fake.arrived(&key("lobby"), Identity(1), Environment::Normal, 7);
        fake
    }

    fn arrived(&self, key: &Key, identity: Identity, environment: Environment, seed: i64) {
        self.opened.set(self.opened.get() + 1);
        let number = WorldNumber {
            index: self.opened.get(),
            generation: 1,
        };
        self.loaded
            .borrow_mut()
            .insert(key.clone(), (number, identity));
        let arrival = Arrival {
            key: key.clone(),
            number,
            usual_name: key.path().into(),
            identity: Some(identity),
            environment,
            seed,
        };
        self.change(&mut |view| {
            assert_eq!(arrive(view, &arrival), None);
        });
    }

    /// What the server does between two turns. Answers why it has not done what it was asked for.
    fn tick(&self) -> Option<Message> {
        if let Some((key, how)) = self.opening.take() {
            let done = match self.refusal.get() {
                Refusal::OpenLater => {
                    // It has written a part by then.
                    let part = Path::new(DIMENSIONS).join(key.path()).join("level.dat");
                    if !how.is_old {
                        folders::write(&self.tree, &part, b"").unwrap();
                    }
                    Err("refused".into())
                }
                _ => self.make(&key, &how).map_err(|error| error.to_string()),
            };
            match done {
                Ok((identity, seed)) => self.arrived(&key, identity, how.environment, seed),
                Err(why) => return Some(Message::text(why)),
            }
        }
        if let Some(key) = self.leaving.take() {
            if self.refusal.get() == Refusal::UnloadOnce {
                self.refusal.set(Refusal::Nothing);
                self.kept.set(self.kept.get() + 1);
                return Some(Message::text("refused"));
            }
            if self.refusal.get() == Refusal::UnloadLater || !self.people.borrow().is_empty() {
                return Some(Message::text("refused"));
            }
            self.loaded.borrow_mut().remove(&key);
        }
        let rest = self.copies_for.get();
        self.copies_for.set(rest.saturating_sub(1));
        if rest == 0
            && let Some((from, to)) = self.copying.take()
        {
            let copied = match self.refusal.get() {
                Refusal::CopyLater => Err("refused".into()),
                _ => self.copy(&from, &to).map_err(|error| error.to_string()),
            };
            self.copied.replace(Some(copied));
        }
        if !self.are_stuck.get() {
            self.people.borrow_mut().pop();
        }
        None
    }

    /// Copies a loaded world as the server does: elsewhere, with an identity nobody else has, and then
    /// to its place.
    fn copy(&self, from: &Key, to: &Key) -> io::Result<()> {
        let tree = &self.tree;
        let staged = Path::new("world/.deleted-worlds/0");
        let [from, to] = [from, to].map(|key| Path::new(DIMENSIONS).join(key.path()));
        folders::make(tree, Path::new("world/.deleted-worlds"))?;
        let copied = Work::copy(&from, staged).run(tree);
        let copied = copied.map_err(|why| io::Error::other(why.to_string()));
        let done = copied.and_then(|_| {
            let identity = identity_file(Identity(900));
            folders::write(tree, &staged.join("data/paper/metadata.dat"), &identity)?;
            folders::rename(tree, staged, &to)?;
            // It is there, so the server only notes that this has failed.
            let _ = folders::flush_rename(tree, staged, &to);
            Ok(())
        });
        if done.is_err() && tree.has(staged.join("level.dat")) {
            let _ = Work::delete(staged).run(tree);
        }
        done
    }

    /// Opens a world, or makes it as the server does: a mark first, and it goes when all is there.
    fn make(&self, key: &Key, how: &Opening) -> io::Result<(Identity, i64)> {
        let tree = &self.tree;
        let folder = Path::new(DIMENSIONS).join(key.path());
        let mark = folder.join("soulshale-unfinished-world");
        let write = |name: &str, content: &[u8]| {
            let file = folder.join(name);
            if tree.has(&file) {
                return Ok(());
            }
            folders::write(tree, &file, content)
        };
        let is_new = !tree.has(folder.join("level.dat")) || tree.has(&mark);
        if is_new && how.is_old {
            return Err(io::ErrorKind::NotFound.into());
        }
        if is_new {
            write("soulshale-unfinished-world", b"")?;
        }
        // Always the same for the same world, so that two runs can be compared.
        let seed = if is_new {
            how.seed.unwrap()
        } else {
            let level = tree.content(folder.join("level.dat"));
            str::from_utf8(&level).unwrap().parse().unwrap()
        };
        let given = folder.join("uid.dat");
        let new = if tree.has(&given) {
            let given = tree.content(&given).try_into().unwrap();
            Identity(u128::from_be_bytes(given))
        } else if how.is_old {
            // The server makes it from the name.
            Identity(1000 + key.path().bytes().map(u128::from).sum::<u128>())
        } else {
            Identity(100 + u128::from(seed.cast_unsigned()))
        };
        write("level.dat", seed.to_string().as_bytes())?;
        write("region/r.0.0.swr", b"new")?;
        let settings = settings_file(how.environment);
        write("data/minecraft/world_gen_settings.dat", &settings)?;
        write("data/paper/metadata.dat", &identity_file(new))?;
        if is_new {
            tree.remove_file(&mark)?;
            tree.flush(&folder)?;
        }
        let file = tree.content(folder.join("data/paper/metadata.dat"));
        let is = |identity: &Identity| identity_file(*identity) == file;
        let known = [1, 2, 3, 4, 5]
            .map(Identity)
            .into_iter()
            .chain([new])
            .chain((501..520).map(Identity))
            .find(is);
        let identity = known.unwrap();
        // The server refuses two worlds with the same one.
        let mut loaded = self
            .loaded
            .borrow()
            .values()
            .map(|(_, own)| *own)
            .collect::<Vec<_>>();
        loaded.push(Identity(2));
        assert!(key.path() == "mine" || !loaded.contains(&identity), "{key}");
        Ok((identity, seed))
    }

    fn around<'a>(&'a self, places: &'a Places) -> Around<'a> {
        Around {
            disk: &self.tree,
            places,
            server: self,
        }
    }

    /// Turns until the operation is over. `None`: the tree was cut off.
    fn drive(&self, mut run: Run) -> Option<(Ending, Vec<Message>)> {
        let (places, mut now) = (places(), Duration::ZERO);
        let (mut failed, mut said) = (None, Vec::new());
        for _ in 0..1000 {
            let turn = run.turn(&self.around(&places), failed.take(), now);
            if self.tree.is_cut() {
                return None;
            }
            if run.has_new_going() && self.is_sweeping.get() {
                self.sweep();
            }
            match turn {
                Turn::Again => {}
                Turn::Tell(deed) => self.told.borrow_mut().push(*deed),
                Turn::OnTick => {
                    run.shift(&self.around(&places));
                    if self.tree.is_cut() {
                        return None;
                    }
                }
                Turn::Later { ticks, why } => {
                    said.extend(why);
                    failed = self.tick();
                    now += Duration::from_millis(50) * u32::try_from(ticks).unwrap();
                    if now > Duration::from_secs(3) {
                        self.is_backing_up.set(false);
                    }
                }
                Turn::Over(ending, _) => {
                    // What refused it does so no longer.
                    self.refusal.set(Refusal::Nothing);
                    for load in run.after(&self.around(&places), &ending).loads {
                        let (loaded, _) = self.run(Box::new(load))?;
                        assert_eq!(loaded, Ending::Done, "after {run:?}");
                    }
                    return Some((ending, said));
                }
            }
        }
        panic!("{run:?} never ends");
    }

    fn run(&self, operation: Box<dyn Operation>) -> Option<(Ending, Vec<Message>)> {
        match Run::begin(operation, 1, &self.around(&places())) {
            Err(_) if self.tree.is_cut() => None,
            run => self.drive(run.unwrap().ordered(Some(order()))),
        }
    }

    /// Deletes what nobody needs any more.
    fn sweep(&self) {
        let places = places();
        while let Some((_, work)) = self.around(&places).going(&[]) {
            work.run(&self.tree).unwrap();
        }
        let left = self.tree.below(places.work());
        let is_left = |path: &PathBuf| {
            let path = path.to_string_lossy();
            path.contains("going-") || path.contains("copy-")
        };
        assert!(!left.keys().any(is_left), "{:?}", left.keys());
    }

    /// Everything on the disk that has to be right, and which worlds are open for players.
    fn outcome(&self) -> (BTreeMap<PathBuf, Option<Vec<u8>>>, Vec<Key>) {
        let mut files = self.tree.below("");
        // A crash may leave the part of a file, which the next one replaces.
        files.retain(|path, content| {
            let is_part = path.extension().is_some_and(|end| end == "part");
            // Which number a copy gets is up to the server, also if it gives up later.
            let drawn = [
                "world/dimensions/minecraft/copy",
                "plugins/soulworlds/deleted/7/world",
            ];
            let files = ["data/paper", "uid.dat"];
            let mut drawn = drawn
                .iter()
                .flat_map(|world| files.map(|file| Path::new(world).join(file)));
            let is_drawn = drawn.any(|drawn| path.starts_with(drawn));
            // What nobody needs any more goes later, and a number is never given twice.
            let is_going = path.starts_with("plugins/soulworlds/work")
                && path
                    .iter()
                    .any(|name| name.to_string_lossy().starts_with("going-"));
            let is_last =
                path == &Path::new(DELETED).join("last") || path.ends_with("work/orders.toml");
            // The server clears its own away.
            let is_staged = path.starts_with("world/.deleted-worlds");
            content.is_some() && !is_part && !is_staged && !is_drawn && !is_going && !is_last
        });
        // The next start takes a record away that has no world.
        let all = files.clone();
        files.retain(|path, _| {
            let world = path.with_file_name("world");
            !path.ends_with(RECORD) || all.keys().any(|other| other.starts_with(&world))
        });
        let view = self.view();
        let open = view.worlds().iter().filter(|world| world.is_open());
        (files, open.map(|world| world.entry.key.clone()).collect())
    }
}

impl Server for Fake {
    fn find(&self, key: &Key) -> Loaded {
        if let Some((number, _)) = self.loaded.borrow().get(key) {
            return Loaded::Open(*number);
        }
        let opening = self.opening.borrow();
        if opening.as_ref().is_some_and(|(own, _)| own == key) {
            Loaded::Opening
        } else {
            Loaded::Gone
        }
    }

    fn open(&self, key: &Key, how: &Opening) -> Result<(), String> {
        if self.refusal.get() == Refusal::OpenAtOnce {
            return Err("refused".into());
        }
        self.opening.replace(Some((key.clone(), how.clone())));
        Ok(())
    }

    fn unload(&self, key: &Key, _is_saved: bool) -> Result<(), String> {
        if self.refusal.get() == Refusal::UnloadAtOnce {
            return Err("refused".into());
        }
        self.leaving.replace(Some(key.clone()));
        Ok(())
    }

    fn snapshot(&self, key: &Key, to: &Key, speed: u64) -> Result<bool, String> {
        assert!(!self.is_backing_up.get() && self.find(key) != Loaded::Gone);
        match self.refusal.get() {
            Refusal::CopyAtOnce => return Err("refused".into()),
            Refusal::NoCopy => return Ok(false),
            _ => {}
        }
        self.speed.set(speed);
        self.copying.replace(Some((key.clone(), to.clone())));
        Ok(true)
    }

    fn far(&self, _to: &Key) -> Option<Far> {
        let rest = u64::from(self.copies_for.get());
        self.is_copying().then_some(Far {
            done: 9_000_000 - rest * 1_000_000,
            all: 9_000_000,
        })
    }

    fn copied(&self, _to: &Key) -> Option<Result<(), String>> {
        self.copied.take()
    }

    fn is_copying(&self) -> bool {
        self.copying.borrow().is_some()
    }

    fn delete(&self, key: &Key) -> Result<(), String> {
        assert!(!self.is_backing_up.get() && self.find(key) == Loaded::Gone);
        let folder = Path::new(DIMENSIONS).join(key.path());
        let delete = || Work::delete(&folder).run(&self.tree);
        // One failure does not keep the server from it.
        let done = delete().or_else(|_| delete());
        done.map(|_| ()).map_err(|error| error.to_string())
    }

    fn people(&self, key: &Key) -> Vec<Box<str>> {
        if key.path() == "lobby" {
            self.people.borrow().clone()
        } else {
            Vec::new()
        }
    }

    fn is_needed(&self, key: &Key) -> bool {
        // Somebody has set out right after it was closed.
        let view = self.view();
        let status = view.get(key).map(|world| &world.status);
        self.is_needed.get() && matches!(status, Some(Status::Leaving(_)))
    }

    fn send_away(&self, _key: &Key) {}

    fn is_configured(&self, _key: &Key) -> bool {
        false
    }

    fn is_backing_up(&self) -> bool {
        self.is_backing_up.get()
    }

    fn now(&self) -> u64 {
        9000
    }

    fn room(&self, _folder: &Path) -> Option<u64> {
        Some(self.room.get())
    }

    fn draw(&self) -> Identity {
        self.drawn.set(self.drawn.get() + 1);
        Identity(500 + self.drawn.get())
    }

    fn clock(&self) -> Duration {
        let passed = if self.is_slow.get() { 6000 } else { 1 };
        self.clock.set(self.clock.get() + passed);
        Duration::from_millis(self.clock.get().into())
    }

    fn view(&self) -> Arc<View> {
        self.view.borrow().clone()
    }

    fn change(&self, edit: &mut dyn FnMut(&mut View)) {
        let mut view = View::clone(&self.view());
        edit(&mut view);
        self.view.replace(Arc::new(view));
        if self.tables == Tables::WithEachChange {
            // It is written again at the end.
            let _ = self.save();
        }
    }

    fn save(&self) -> io::Result<()> {
        let view = self.view();
        let texts = view
            .worlds()
            .iter()
            .map(|world| entry_to_text(&world.entry));
        let text = texts.collect::<Vec<_>>().join("\0");
        folders::write(&self.tree, Path::new(TABLES), text.as_bytes())
    }

    fn note_end(&self, order: &Arc<Order>, ending: &Ending) -> io::Result<()> {
        let ended = Arc::new(Ended {
            order: Arc::clone(order),
            how: ending.into(),
            why: None,
        });
        let ends = Ends::read(&self.tree, &places()).0.with(ended);
        ends.write(&self.tree, &places())
    }
}

/// What everything here is done for.
fn order() -> Arc<Order> {
    Arc::new(Order {
        id: 7,
        plugin: "panel".into(),
        work: "try".into(),
        world: "lobby".into(),
    })
}

fn ended(tree: &Tree) -> Option<Arc<Ended>> {
    let (ends, problems) = Ends::read(tree, &places());
    assert!(problems.is_empty(), "{problems:?}");
    ends.find("panel", 7).cloned()
}

/// Tries every case of every operation, side by side.
fn each(test: impl Fn(&Case, Tables) + Sync) {
    std::thread::scope(|threads| {
        for kind in KINDS {
            let cases = (kind.cases)();
            assert!(!cases.is_empty(), "{}", kind.word);
            for case in cases {
                let test = &test;
                threads.spawn(move || {
                    test(&case, Tables::AtTheEnd);
                    test(&case, Tables::WithEachChange);
                });
            }
        }
    });
}

#[test]
fn a_cut_leaves_what_was_or_what_was_asked_for() {
    each(|case, tables| {
        cut(case, tables, Refusal::Nothing);
        if case.name == "clone what is loaded" {
            cut(case, tables, Refusal::NoCopy);
        }
    });
}

fn cut(case: &Case, tables: Tables, refusal: Refusal) {
    let whole = Fake::running(tree(), refusal, tables);
    let (ending, _) = whole.run((case.operation)()).unwrap();
    assert_eq!(ending, Ending::Done, "{}", case.name);
    // Those that are loaded again afterwards are told as well.
    let told = whole.told.take();
    assert!(!told.is_empty(), "{} is not told", case.name);
    let before = Fake::start(tree(), Refusal::Nothing, tables).outcome().0;
    let after = whole.outcome().0;
    for steps in 0.. {
        let cut = Fake::running(tree().cut_after(steps), refusal, tables);
        let is_done = cut.run((case.operation)()).is_some();
        for loss in Loss::ALL {
            let what = format!("{} cut after {steps}, {loss:?}, {tables:?}", case.name);
            let again = Fake::start(cut.tree.restart(loss), Refusal::Nothing, tables);
            let left = intent::left(&again.tree, &places());
            assert!(left.problems.is_empty(), "{what}: {left:?}");
            let has_intent = !left.operations.is_empty();
            for (number, operation) in left.operations {
                let is_clone = operation.kind().word == "clone";
                let order = left.orders.get(&number).cloned();
                assert!(order.is_some(), "{what}");
                let run = Run::resume(operation, number).ordered(order);
                let (ending, _) = again.drive(run).unwrap();
                let noted = ended(&again.tree).map(|ended| ended.how);
                assert_eq!(noted, Some((&ending).into()), "{what}");
                // The world it was to be a copy of may have changed since.
                let cut = Ending::Failed(Message::new("work.clone.cut"));
                let is_cut = is_clone && ending == cut && again.outcome().0 == before;
                assert!(is_cut || ending == Ending::Done, "{what}: {ending:?}");
            }
            again.sweep();
            let found = again.outcome().0;
            let is_right = found == after || !is_done && found == before;
            assert!(is_right, "{what}: {:?}", found.keys());
            // Either somebody can still learn how it has ended, or nothing has happened.
            let needs_intent = (case.operation)().kind().read.is_some();
            if needs_intent && !has_intent && found != before {
                assert!(ended(&again.tree).is_some(), "{what}");
            }
        }
        if is_done {
            assert!(steps > 0 || before == after, "{}", case.name);
            break;
        }
    }
}

#[test]
fn a_disk_that_fails_once_does_no_harm() {
    each(|case, tables| {
        let whole = Fake::running(tree(), Refusal::Nothing, tables);
        let before = whole.outcome();
        whole.run((case.operation)()).unwrap();
        let after = whole.outcome();
        for step in 1..=whole.tree.steps() {
            let tree = tree().fail_at(step, io::ErrorKind::PermissionDenied);
            let fake = Fake::running(tree, Refusal::Nothing, tables);
            let (ending, _) = fake.run((case.operation)()).unwrap();
            // What the tables lack is written with the next change.
            fake.save().unwrap();
            let expected = if ending == Ending::Done {
                &after
            } else {
                &before
            };
            let is_right = fake.outcome() == *expected;
            assert!(
                is_right,
                "{} step {step}, {tables:?}: {ending:?}",
                case.name
            );
        }
    });
}

#[test]
fn a_world_the_server_keeps_for_a_moment_is_unloaded_all_the_same() {
    let times = AtomicUsize::new(0);
    each(|case, tables| {
        let fake = Fake::running(tree(), Refusal::UnloadOnce, tables);
        let (ending, _) = fake.run((case.operation)()).unwrap();
        assert!(
            !matches!(ending, Ending::Failed(_)),
            "{}: {ending:?}",
            case.name
        );
        times.fetch_add(fake.kept.get(), Relaxed);
    });
    assert!(times.into_inner() > 0);
}

#[test]
fn what_the_server_refuses_is_taken_back() {
    use Refusal::{CopyAtOnce, CopyLater, OpenAtOnce, OpenLater, UnloadAtOnce, UnloadLater};

    let times = AtomicUsize::new(0);
    each(|case, tables| {
        let all = [
            OpenAtOnce,
            OpenLater,
            UnloadAtOnce,
            UnloadLater,
            CopyAtOnce,
            CopyLater,
        ];
        for refusal in all {
            let fake = Fake::running(tree(), refusal, tables);
            let before = fake.outcome();
            let (ending, _) = fake.run((case.operation)()).unwrap();
            if let Ending::Failed(why) = ending {
                assert_eq!(why, Message::text("refused"));
                let found = fake.outcome();
                let is_other = |path: &&PathBuf| found.0.get(*path) != before.0.get(*path);
                let others = found.0.keys().chain(before.0.keys()).filter(is_other);
                let others = others.collect::<Vec<_>>();
                let is_right = others.is_empty() && found.1 == before.1;
                assert!(
                    is_right,
                    "{} {refusal:?}: {others:?} {:?}",
                    case.name, found.1
                );
                times.fetch_add(1, Relaxed);
            }
        }
    });
    assert!(times.into_inner() >= 2 * 2 * KINDS.len());
}

#[test]
fn a_new_world_somebody_may_have_built_in_is_not_deleted_after_a_crash() {
    let create = Create::new(entry("new"), 5);
    let fake = Fake::start(tree(), Refusal::Nothing, Tables::AtTheEnd);
    intent::write(&fake.tree, &places(), 3, &create, None).unwrap();
    fake.run(Box::new(create)).unwrap();
    // Everything was done but the last step, and now its generator is missing.
    let again = Fake::start(fake.tree, Refusal::OpenAtOnce, Tables::AtTheEnd);
    let mut left = intent::left(&again.tree, &places());
    let (number, operation) = left.operations.pop().unwrap();
    let (ending, _) = again.drive(Run::resume(operation, number)).unwrap();
    assert!(matches!(ending, Ending::Unopened(_)));
    assert!(again.tree.has("world/dimensions/minecraft/new/level.dat"));
    let view = again.view();
    let status = &view.get(&key("new")).unwrap().status;
    assert!(matches!(status, Status::Unloaded(Why::Failed(_))));
    assert!(intent::left(&again.tree, &places()).operations.is_empty());
}

#[test]
fn people_leave_first_and_the_world_stays_if_somebody_cannot() {
    let unload = |people| Box::new(Unload::new(key("lobby"), "lobby", people));
    let fake = || {
        let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
        fake.people.replace(vec!["Anna".into(), "Ben".into()]);
        fake
    };
    let (ending, _) = fake().run(unload(People::Stay)).unwrap();
    assert!(matches!(ending, Ending::Failed(_)));

    let there = fake();
    let (ending, said) = there.run(unload(People::Leave)).unwrap();
    assert_eq!((ending, there.loaded.borrow().len()), (Ending::Done, 0));
    assert_ne!(said.len(), 0);

    let there = fake();
    there.are_stuck.set(true);
    let (ending, said) = there.run(unload(People::Leave)).unwrap();
    assert!(matches!(ending, Ending::Failed(_)));
    // Nobody is told the same every tick.
    assert_eq!(said.len(), 1);
    assert!(there.view().get(&key("lobby")).unwrap().is_open());
}

#[test]
fn a_world_nobody_is_in_goes_unless_somebody_is_on_the_way() {
    let rest = || Unload::new(key("lobby"), "lobby", People::Stay).because(Why::Empty);
    let status = |fake: &Fake| fake.view().get(&key("lobby")).unwrap().status.clone();
    let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
    fake.is_needed.set(true);
    let (ending, _) = fake.run(Box::new(rest())).unwrap();
    let needed = Message::new("work.unload.needed");
    assert_eq!(ending, Ending::Failed(needed));
    assert!(matches!(status(&fake), Status::Open(_)));
    fake.is_needed.set(false);
    let (ending, _) = fake.run(Box::new(rest())).unwrap();
    assert_eq!(ending, Ending::Done);
    assert_eq!(status(&fake), Status::Unloaded(Why::Empty));

    let refused = Fake::running(tree(), Refusal::UnloadLater, Tables::AtTheEnd);
    let (ending, _) = refused.run(Box::new(rest())).unwrap();
    assert!(matches!(ending, Ending::Failed(_)) && matches!(status(&refused), Status::Open(_)));
}

#[test]
fn a_backup_is_waited_for_before_a_folder_changes() {
    let fake = Fake::running(tree(), Refusal::OpenLater, Tables::AtTheEnd);
    let before = fake.outcome();
    fake.is_backing_up.set(true);
    let (ending, said) = fake.run(Box::new(Create::new(entry("new"), 5))).unwrap();
    assert!(matches!(ending, Ending::Failed(_)));
    assert_eq!(said, [Message::new("work.backup")]);
    assert_eq!(fake.outcome(), before);
}

#[test]
fn a_loaded_world_is_copied_while_people_are_in_it() {
    let clone = || {
        let unload = Unload::new(key("lobby"), "lobby", People::Stay);
        let resets = Resets {
            rules: true,
            ..Resets::default()
        };
        Box::new(CloneWorld::new(unload, "Twin", key("twin"), resets))
    };
    let run = |refusal| {
        let fake = Fake::running(tree(), refusal, Tables::AtTheEnd);
        fake.people.replace(vec!["Anna".into(); 100]);
        let before = fake.find(&key("lobby"));
        let (ending, said) = fake.run(clone()).unwrap();
        assert_eq!(fake.find(&key("lobby")), before, "it was unloaded");
        (fake, ending, said)
    };
    let (fake, ending, _) = run(Refusal::Nothing);
    assert_eq!(ending, Ending::Done);
    let twin = Path::new(DIMENSIONS).join("twin");
    assert!(!fake.tree.has(twin.join("data/minecraft/game_rules.dat")));
    assert!(fake.tree.has(twin.join("data/minecraft/world_border.dat")));
    // Not the one the server has given it.
    let view = fake.view();
    let identity = view.get(&key("twin")).unwrap().entry.identity;
    assert_eq!(identity, Some(Identity(501)));
    let there = fake.around(&places()).facts(&key("twin"), "Twin").unwrap();
    assert_eq!(there.identity, identity);

    // Told as copies of our own are, and never too slow for the server.
    for (speed, asked) in [(0, 0), (1, 1 << 20), (20, 20_000_000)] {
        let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
        fake.change(&mut |view| Arc::make_mut(&mut view.settings).files.copy_speed = speed);
        fake.copies_for.set(2);
        fake.is_slow.set(true);
        let (ending, said) = fake.run(clone()).unwrap();
        assert_eq!((ending, fake.speed.get()), (Ending::Done, asked));
        let told = |done| Far {
            done,
            all: 9_000_000,
        };
        assert_eq!(
            said,
            [8_000_000, 9_000_000].map(|done| told(done).message())
        );
    }

    // One that has to be unloaded for it stays, for there is somebody.
    let (_, ending, said) = run(Refusal::NoCopy);
    assert!(format!("{ending:?}").contains("work.unload.people"));
    assert_eq!(said, [Message::new("work.clone.unloads")]);
}

#[test]
fn no_world_is_closed_without_a_save_while_the_server_copies_one() {
    let unload = |is_saved: bool| {
        let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
        fake.copying.replace(Some((key("mine"), key("twin"))));
        fake.copies_for.set(50);
        let mut unload = Unload::new(key("lobby"), "lobby", People::Stay);
        if !is_saved {
            unload = unload.without_saving();
        }
        let (ending, said) = fake.run(Box::new(unload)).unwrap();
        assert_eq!((ending, fake.loaded.borrow().len()), (Ending::Done, 0));
        assert_eq!(fake.is_copying(), is_saved);
        said
    };
    assert_eq!(unload(false), [Message::new("work.snapshot")]);
    assert_eq!(unload(true), []);
}

#[test]
fn what_cannot_be_done_is_refused_before_anything_changes() {
    let fake = Fake::running(
        tree()
            .file("world/dimensions/minecraft/odd/notes.txt", "")
            .file("Big/level.dat", ""),
        Refusal::Nothing,
        Tables::AtTheEnd,
    );
    let mut nether = entry("found");
    nether.environment = Environment::Nether;
    let mut big = entry("big");
    big.name = "Big".into();
    let import = |entry| Box::new(Import::new(entry, Check::Folder)) as Box<dyn Operation>;
    let load = |name| Box::new(Load::new(key(name), name, Check::Folder)) as Box<dyn Operation>;
    let unload = |name| Box::new(Unload::new(key(name), name, People::Stay));
    let refused: [(Box<dyn Operation>, &str); 12] = [
        (
            Box::new(Create::new(entry("mine"), 5)),
            "work.create.exists",
        ),
        (Box::new(Create::new(entry("odd"), 5)), "work.create.folder"),
        (
            Box::new(Create::new(entry("found"), 5)),
            "work.create.folder",
        ),
        (import(entry("mine")), "work.import.known"),
        (import(entry("odd")), "work.folder.no-world"),
        (import(entry("nowhere")), "work.folder.missing"),
        (import(big), "work.folder.capitals"),
        (import(nether), "work.folder.kind"),
        (load("lobby"), "work.load.loaded"),
        (load("nowhere"), "work.unknown"),
        (unload("mine"), "work.unload.gone"),
        (Box::new(Remove::new(*unload("nowhere"))), "work.unknown"),
    ];
    let steps = fake.tree.steps();
    for (operation, why) in refused {
        let what = format!("{operation:?}");
        let refused = Run::begin(operation, 1, &fake.around(&places())).unwrap_err();
        assert!(format!("{refused:?}").contains(why), "{what}: {refused:?}");
    }
    assert_eq!(fake.tree.steps(), steps);
    let mut view = View::clone(&fake.view());
    view.is_closed = true;
    assert!(check(&*load("mine"), &view).is_err());
}

#[test]
fn an_import_gives_back_what_was_known_and_a_copy_gets_a_number_of_its_own() {
    let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
    for name in ["gone", "copy"] {
        let plain = Entry::new(name, key(name), Environment::Normal);
        fake.run(Box::new(Import::new(plain, Check::Folder)))
            .unwrap();
    }
    let view = fake.view();
    let known = |name| &view.get(&key(name)).unwrap().entry;
    assert_eq!(**known("gone"), entry("gone"));
    assert_ne!(known("copy").identity, known("mine").identity);
    assert!(known("copy").properties.play.pvp);
}

#[test]
fn copies_that_have_had_the_same_name_are_not_the_same_world() {
    let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
    let mut seen = Vec::new();
    for _ in 0..2 {
        let unload = Unload::new(key("lobby"), "lobby", People::Leave);
        let copy = CloneWorld::new(unload, "Twin", key("twin"), Resets::default());
        fake.run(Box::new(copy)).unwrap();
        seen.push(fake.view().get(&key("twin")).unwrap().entry.identity);
        let unload = Unload::new(key("twin"), "Twin", People::Leave);
        fake.run(Box::new(Delete::new(unload))).unwrap();
    }
    assert!(seen[0].is_some() && seen[0] != seen[1], "{seen:?}");
}

#[test]
fn a_world_that_is_made_anew_has_nothing_of_the_old_one_but_what_it_shall_keep() {
    let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
    let unload = Unload::new(key("lobby"), "lobby", People::Leave);
    let resets = Resets {
        border: true,
        ..Resets::default()
    };
    let regenerate = Regenerate::new(unload, NewSeed::Of(9), resets);
    fake.run(Box::new(regenerate)).unwrap();
    let new = Path::new(DIMENSIONS).join("lobby");
    let old = Path::new(DELETED).join("8/world");
    assert_eq!(fake.tree.content(new.join("region/r.0.0.swr")), b"new");
    assert_eq!(fake.tree.content(old.join("region/r.0.0.swr")), b"lobby");
    let rules = new.join("data/minecraft/game_rules.dat");
    assert_eq!(fake.tree.content(rules), b"lobby");
    assert!(!fake.tree.has(new.join("data/minecraft/world_border.dat")));
    let view = fake.view();
    let world = view.get(&key("lobby")).unwrap();
    assert!(world.is_open());
    assert_eq!(
        (world.entry.identity, world.entry.seed),
        (Some(Identity(1)), Some(9))
    );
    assert!(!world.entry.properties.play.pvp);
    assert_eq!(view.kept.find(8).unwrap().entry.seed, Some(7));
}

#[test]
fn a_name_is_free_at_once_and_a_number_is_never_given_twice() {
    let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
    let run = |operation| assert_eq!(fake.run(operation).unwrap().0, Ending::Done);
    let region = Path::new(DIMENSIONS).join("lobby/region/r.0.0.swr");
    for number in 8..18 {
        let unload = Unload::new(key("lobby"), "lobby", People::Leave);
        run(Box::new(Delete::new(unload)));
        assert!(fake.view().get(&key("lobby")).is_none());
        let mut entry = entry("lobby");
        entry.identity = None;
        run(Box::new(Create::new(entry, 5)));
        assert_eq!(fake.tree.content(&region), b"new");
        let kept = fake.view().kept.find(number).unwrap().clone();
        run(Box::new(Purge::new(&kept).unwrap()));
    }
    fake.sweep();
    assert_eq!(fake.view().kept.all().len(), 3);
}

#[test]
fn a_world_comes_back_as_it_was() {
    let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
    let before = fake.outcome();
    let unload = Unload::new(key("lobby"), "lobby", People::Leave);
    fake.run(Box::new(Delete::new(unload))).unwrap();
    let kept = fake.view().kept.find(8).unwrap().clone();
    fake.run(Box::new(Restore::new(&kept).unwrap())).unwrap();
    assert_eq!(fake.outcome(), before);
}

#[test]
fn a_full_disk_leaves_no_part_of_a_copy() {
    let clone = |name| {
        let unload = Unload::new(key(name), name, People::Leave);
        Box::new(CloneWorld::new(
            unload,
            "twin",
            key("twin"),
            Resets::default(),
        ))
    };
    // It is refused if that is known before.
    let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
    for (room, name, why) in [
        (20, "mine", "work.clone.room"),
        (20, "lobby", "work.clone.room"),
        (1_000_000, "lobby", "work.clone.reserve"),
    ] {
        fake.room.set(room);
        let refused = Run::begin(clone(name), 1, &fake.around(&places())).unwrap_err();
        assert!(format!("{refused:?}").contains(why), "{refused:?}");
    }

    // Others may fill it meanwhile.
    for name in ["mine", "lobby"] {
        let mut has_failed = false;
        for room in (10_000..30_000).step_by(1000) {
            let big = Path::new(DIMENSIONS).join(name).join("region/r.1.0.swr");
            let tree = tree().file(big, vec![7; 20_000]).room(room);
            let fake = Fake::running(tree, Refusal::Nothing, Tables::AtTheEnd);
            let before = fake.outcome();
            let run = Run::begin(clone(name), 1, &fake.around(&places())).unwrap();
            fake.is_sweeping.set(true);
            let (ending, _) = fake.drive(run).unwrap();
            if ending == Ending::Done {
                continue;
            }
            has_failed = true;
            fake.sweep();
            assert_eq!(fake.outcome(), before, "{name} {room}");
        }
        assert!(has_failed, "{name}");
    }
}

#[test]
fn a_world_on_another_disk_stays_where_it_is() {
    let tree = fill(Tree::new().disk("world", 2));
    let fake = Fake::running(tree, Refusal::Nothing, Tables::AtTheEnd);
    let before = fake.outcome();
    let unload = Unload::new(key("lobby"), "lobby", People::Leave);
    let (ending, _) = fake.run(Box::new(Delete::new(unload))).unwrap();
    assert_eq!(ending, Ending::Failed(Message::new("work.shift.disks")));
    assert_eq!(fake.outcome(), before);
}

#[test]
fn others_are_told_what_has_become_of_which_world() {
    use crate::outside::Deed;

    let told = |operation: Box<dyn Operation>| {
        let fake = Fake::running(tree(), Refusal::Nothing, Tables::AtTheEnd);
        let (ending, _) = fake.run(operation).unwrap();
        assert_eq!(ending, Ending::Done);
        let deed: Deed = fake.told.borrow()[0].clone();
        deed.news(None, &fake.view()).as_str().to_owned()
    };
    let lobby = || Unload::new(key("lobby"), "lobby", People::Leave);
    let named = |before: &str, name: &str, identity: u128| {
        let identity = Identity(identity);
        format!(
            "{before}name={name}\n{before}world=minecraft:{name}\n{before}identity={identity}\n"
        )
    };
    let is_new = |news: &str| news.lines().any(|line| line.starts_with("identity="));

    let news = told(Box::new(Delete::new(lobby())));
    let lines = named("", "lobby", 1) + "kept=8\nloaded=false\n";
    assert_eq!(news, format!("change=deleted\n{lines}"));
    let news = told(Box::new(Delete::new(lobby()).for_good()));
    let gone = named("", "lobby", 1) + "loaded=false\nlast=";
    assert!(
        news.starts_with(&format!("change=deleted\n{gone}")),
        "{news}"
    );
    let news = told(Box::new(Regenerate::new(
        lobby(),
        NewSeed::Same,
        Resets::default(),
    )));
    let lines = named("", "lobby", 1) + "kept=8\nloaded=true\n";
    assert_eq!(news, format!("change=regenerated\n{lines}"));

    let news = told(Box::new(
        Restore::new(&kept(5))
            .unwrap()
            .called("Other", key("other")),
    ));
    assert!(
        news.contains(&named("from-", "old", entry("old").identity.unwrap().0)),
        "{news}"
    );
    assert!(news.ends_with("back=5\nwas=deleted\nloaded=true\n") && news.contains("name=Other\n"));
    let news = told(Box::new(
        Restore::new(&kept(6)).unwrap().instead_of(lobby()),
    ));
    assert!(news.starts_with("change=exchanged\n") && news.contains(&named("left-", "lobby", 1)));
    assert!(news.contains("kept=8\nback=6\n"), "{news}");
    let news = told(Box::new(Purge::new(&kept(7)).unwrap()));
    assert!(news.starts_with("change=purged\nname=former\n"), "{news}");
    // Another world has its identity.
    assert!(
        news.ends_with("back=7\nwas=deleted\nloaded=false\nlast=false\n"),
        "{news}"
    );

    let copy = CloneWorld::new(lobby(), "Twin", key("twin"), Resets::default());
    let news = told(Box::new(copy));
    assert!(
        news.starts_with("change=cloned\nname=Twin\n") && is_new(&news),
        "{news}"
    );
    assert!(news.contains(&named("from-", "lobby", 1)), "{news}");
}
