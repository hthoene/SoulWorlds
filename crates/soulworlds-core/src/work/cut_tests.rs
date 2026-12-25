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

use super::nbt::{self, Tag};
use super::start::{Arrival, arrive};
use super::*;
use crate::store::{entry_from_text, entry_to_text};
use crate::view::{Status, WorldNumber};
use crate::world::Identity;

const TABLES: &str = "plugins/soulworlds/worlds.toml";
const DIMENSIONS: &str = "world/dimensions/minecraft";

/// What an operation is tried with.
pub(super) struct Case {
    pub name: &'static str,
    pub operation: fn() -> Box<dyn Operation>,
}

/// The world with this name as everybody finds it: `lobby` is loaded, `mine` is not, `copy` is a
/// copy of it and `found` a world from elsewhere, both of which nobody knows. `gone` was removed.
pub(super) fn entry(name: &str) -> Entry {
    let key = Key::parse(name).unwrap();
    let mut entry = Entry::new(name, key, Environment::Normal);
    let number = match name {
        "lobby" => 1,
        "mine" | "copy" => 2,
        "found" => 3,
        "gone" => 4,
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
    let mut tree = Tree::new().folder(DIMENSIONS).folder("plugins/soulworlds");
    for name in ["lobby", "mine", "copy", "found", "gone"] {
        let folder = PathBuf::from(DIMENSIONS).join(name);
        let entry = entry(name);
        let settings = settings_file(entry.environment);
        tree = tree
            .file(folder.join("level.dat"), "7")
            .file(folder.join("region/r.0.0.swr"), name)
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
    people: RefCell<Vec<Box<str>>>,
    are_stuck: Cell<bool>,
    is_backing_up: Cell<bool>,
    refusal: Refusal,
    tables: Tables,
    opened: Cell<u32>,
}

impl Fake {
    /// A server that has just started: it has read the tables and loaded nothing.
    fn start(tree: Tree, refusal: Refusal, tables: Tables) -> Self {
        let mut view = View::default();
        let text = String::from_utf8(tree.content(TABLES)).unwrap();
        for text in text.split('\0').filter(|text| !text.is_empty()) {
            view.put(entry_from_text(text).unwrap());
        }
        Self {
            tree,
            view: RefCell::new(Arc::new(view)),
            loaded: RefCell::default(),
            opening: RefCell::default(),
            leaving: RefCell::default(),
            people: RefCell::default(),
            are_stuck: Cell::new(false),
            is_backing_up: Cell::new(false),
            refusal,
            tables,
            opened: Cell::new(0),
        }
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
            let done = match self.refusal {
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
            if self.refusal == Refusal::UnloadLater || !self.people.borrow().is_empty() {
                return Some(Message::text("refused"));
            }
            self.loaded.borrow_mut().remove(&key);
        }
        if !self.are_stuck.get() {
            self.people.borrow_mut().pop();
        }
        None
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
        let new = Identity(100 + u128::from(seed.cast_unsigned()));
        write("level.dat", seed.to_string().as_bytes())?;
        write("region/r.0.0.swr", key.path().as_bytes())?;
        let settings = settings_file(how.environment);
        write("data/minecraft/world_gen_settings.dat", &settings)?;
        write("data/paper/metadata.dat", &identity_file(new))?;
        if is_new {
            tree.remove_file(&mark)?;
            tree.flush(&folder)?;
        }
        let file = tree.content(folder.join("data/paper/metadata.dat"));
        let is = |identity: &Identity| identity_file(*identity) == file;
        let known = [1, 2, 3, 4].map(Identity).into_iter().chain([new]).find(is);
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
            match turn {
                Turn::Again => {}
                Turn::Later { ticks, why } => {
                    said.extend(why);
                    failed = self.tick();
                    now += Duration::from_millis(50) * u32::try_from(ticks).unwrap();
                    if now > Duration::from_secs(3) {
                        self.is_backing_up.set(false);
                    }
                }
                Turn::Over(ending, _) => return Some((ending, said)),
            }
        }
        panic!("{run:?} never ends");
    }

    fn run(&self, operation: Box<dyn Operation>) -> Option<(Ending, Vec<Message>)> {
        match Run::begin(operation, 1, &self.around(&places())) {
            Err(_) if self.tree.is_cut() => None,
            run => self.drive(run.unwrap()),
        }
    }

    /// Everything on the disk that has to be right, and which worlds are open for players.
    fn outcome(&self) -> (BTreeMap<PathBuf, Option<Vec<u8>>>, Vec<Key>) {
        let mut files = self.tree.below("");
        // A crash may leave the part of a file, which the next one replaces.
        files.retain(|path, content| {
            let is_part = path.extension().is_some_and(|end| end == "part");
            // Which number a copy gets is up to the server, also if it gives up later.
            let is_drawn = path.starts_with("world/dimensions/minecraft/copy/data/paper");
            content.is_some() && !is_part && !is_drawn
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
        if self.refusal == Refusal::OpenAtOnce {
            return Err("refused".into());
        }
        self.opening.replace(Some((key.clone(), how.clone())));
        Ok(())
    }

    /// It stands in the folder, so that a crash before it shows.
    fn aim(&self, key: &Key, spawn: Spawn) {
        let file = Path::new(DIMENSIONS).join(key.path()).join("spawn");
        let write = || folders::write(&self.tree, &file, format!("{spawn:?}").as_bytes());
        // One failure does not keep the server from it.
        let _ = write().or_else(|_| write());
    }

    fn unload(&self, key: &Key, _is_saved: bool) -> Result<(), String> {
        if self.refusal == Refusal::UnloadAtOnce {
            return Err("refused".into());
        }
        self.leaving.replace(Some(key.clone()));
        Ok(())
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

    fn send_away(&self, _key: &Key) {}

    fn is_configured(&self, _key: &Key) -> bool {
        false
    }

    fn is_backing_up(&self) -> bool {
        self.is_backing_up.get()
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
        let whole = Fake::running(tree(), Refusal::Nothing, tables);
        let (ending, _) = whole.run((case.operation)()).unwrap();
        assert_eq!(ending, Ending::Done, "{}", case.name);
        let before = Fake::start(tree(), Refusal::Nothing, tables).outcome().0;
        let after = whole.outcome().0;
        for steps in 0.. {
            let cut = Fake::running(tree().cut_after(steps), Refusal::Nothing, tables);
            let is_done = cut.run((case.operation)()).is_some();
            for loss in Loss::ALL {
                let what = format!("{} cut after {steps}, {loss:?}, {tables:?}", case.name);
                let again = Fake::start(cut.tree.restart(loss), Refusal::Nothing, tables);
                let left = intent::left(&again.tree, &places());
                assert!(left.problems.is_empty(), "{what}: {left:?}");
                for (number, operation) in left.operations {
                    let (ending, _) = again.drive(Run::resume(operation, number)).unwrap();
                    assert_eq!(ending, Ending::Done, "{what}");
                }
                let found = again.outcome().0;
                let is_right = found == after || !is_done && found == before;
                assert!(is_right, "{what}: {:?}", found.keys());
            }
            if is_done {
                assert!(steps > 0 || before == after, "{}", case.name);
                break;
            }
        }
    });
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
fn what_the_server_refuses_is_taken_back() {
    use Refusal::{OpenAtOnce, OpenLater, UnloadAtOnce, UnloadLater};

    let times = AtomicUsize::new(0);
    each(|case, tables| {
        for refusal in [OpenAtOnce, OpenLater, UnloadAtOnce, UnloadLater] {
            let fake = Fake::running(tree(), refusal, tables);
            let before = fake.outcome();
            let (ending, _) = fake.run((case.operation)()).unwrap();
            if let Ending::Failed(why) = ending {
                assert_eq!(why, Message::text("refused"));
                let is_right = fake.outcome() == before;
                assert!(is_right, "{} {refusal:?}", case.name);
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
    intent::write(&fake.tree, &places(), 3, &create).unwrap();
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
