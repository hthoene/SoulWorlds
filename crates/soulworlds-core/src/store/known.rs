//! The state in force and the files behind it.

use std::convert::Infallible;
use std::fs;
use std::io::{self, ErrorKind, Write as _};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit::config::Current;
use soulkit::files::{NewFile, Problem};
use soulkit::folders::{Disk as _, RealDisk};
use soulkit::message::Message;
use soulkit::state::{Follow, State};

use super::names::{Kept, NamesFile};
use super::worlds::{Change, FILE, Found, differences, read, told};
use super::{versions, worlds};
use crate::anchor::Anchor;
use crate::group::Group;
use crate::link::Link;
use crate::name::Key;
use crate::named::All;
use crate::portal::Portal;
use crate::settings::{self, Settings};
use crate::view::View;
use crate::world::Entry;

/// What SoulWorlds knows, and the files it comes from. `F` does what has to happen around a change,
/// such as waking handlers.
///
/// ```
/// # let folder = soulkit::testing::folder("known-example");
/// use soulworlds_core::name::new_world;
/// use soulworlds_core::store::Known;
/// use soulworlds_core::world::{Entry, Environment};
///
/// let (known, problems) = Known::open(folder.clone(), ());
/// assert!(problems.is_empty() && known.read().worlds().is_empty());
/// let (name, key) = new_world("Arena").unwrap();
/// known.change(|view| view.put(Entry::new(name, key, Environment::Normal)));
/// known.save()?;
/// assert!(std::fs::read_to_string(folder.join("worlds.toml"))?.contains("[worlds.arena]"));
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug)]
pub struct Known<F> {
    folder: PathBuf,
    state: State<View>,
    follow: F,
    settings: Arc<Current<Settings>>,
    /// One at a time keeps the last versions of the settings.
    keeping: Mutex<()>,
    file: Mutex<WorldsFile>,
    written: Mutex<Written>,
    anchors: Mutex<NamesFile<Anchor>>,
    links: Mutex<NamesFile<Link>>,
    portals: Mutex<NamesFile<Portal>>,
    groups: Mutex<NamesFile<Group>>,
}

/// What commands do with the files. All of it touches files, so it belongs into the background.
pub trait Files: Send + Sync {
    /// Reads settings and worlds again. A file with mistakes changes nothing.
    fn reload(&self) -> Renewed;

    /// The settings as they stand in the file. Those that wait for a restart are not in force yet.
    /// Touches no files.
    fn stored(&self) -> Arc<Settings>;

    /// Sets a setting in the file and in force, typed as in the file or without its quotes and
    /// brackets. Answers the value as it stands there now.
    fn configure(&self, key: &str, typed: &str) -> Result<Configured, Vec<Problem>>;

    /// Changes several settings at once. Answers those that count only after a restart.
    fn settle(
        &self,
        edit: &mut dyn FnMut(&Settings) -> Settings,
    ) -> Result<Vec<String>, Vec<Problem>>;
}

/// What reading the files again has led to.
#[derive(Clone, Debug, Default)]
pub struct Renewed {
    /// What is wrong with the settings.
    pub settings: Vec<Problem>,
    /// What is wrong with the worlds, the anchors, the links, the portals and the groups.
    pub worlds: Vec<Problem>,
    /// What is different about worlds.
    pub changes: Vec<Change>,
}

/// A setting that has been set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Configured {
    /// Its value as it stands in the file.
    pub value: String,
    /// Whether it counts only after a restart.
    pub is_at_start: bool,
}

/// What was last written into `worlds.toml` or read from it.
#[derive(Clone, Debug, Default)]
pub struct Written {
    /// The worlds as they stand there.
    pub entries: Vec<Arc<Entry>>,
    /// Why the last attempt to write it has failed.
    pub problem: Option<String>,
}

impl Written {
    /// The world with this key.
    pub fn get(&self, key: &Key) -> Option<&Arc<Entry>> {
        self.entries.iter().find(|entry| entry.key == *key)
    }
}

/// `worlds.toml` and what is known to stand in it.
#[derive(Debug)]
struct WorldsFile {
    folder: PathBuf,
    saved: Vec<Arc<Entry>>,
    /// Whether it cannot be read. Then it is not written either.
    is_damaged: bool,
}

impl<F: Follow<View>> Known<F> {
    /// Reads the files of the plugin's folder. If `worlds.toml` is damaged, the view is
    /// [closed](View::is_closed) and the file stays as it is. Touches files.
    pub fn open(folder: PathBuf, follow: F) -> (Self, Vec<Problem>) {
        let (settings, mut problems) = Current::open(folder.join(settings::FILE));
        let mut anchors = NamesFile::new(folder.clone());
        let mut links = NamesFile::new(folder.clone());
        let mut portals = NamesFile::new(folder.clone());
        let mut groups = NamesFile::new(folder.clone());
        let mut file = WorldsFile {
            folder,
            saved: Vec::new(),
            is_damaged: false,
        };
        let mut view = View::new(settings.get(), Vec::new());
        view.has_links = view.settings.parts.netherportals;
        match file.read() {
            Ok(found) => {
                problems.extend(found.problems);
                view.put_all(found.entries.iter().cloned());
                file.saved = found.entries;
            }
            Err(damage) => {
                problems.extend(damage);
                view.is_closed = true;
            }
        }
        let (found, wrong) = anchors.read();
        view.anchors = found;
        problems.extend(wrong);
        let (found, wrong) = links.read();
        view.links = found;
        problems.extend(wrong);
        let (found, wrong) = portals.read();
        view.change_portals(|all| *all = found);
        view.run_portals(view.settings.parts.portals);
        problems.extend(wrong);
        let (found, wrong) = groups.read();
        view.change_groups(|all| *all = found);
        view.has_inventories = view.settings.parts.inventories;
        problems.extend(wrong);
        let written = Written {
            entries: file.saved.clone(),
            problem: None,
        };
        let known = Self {
            folder: file.folder.clone(),
            state: State::new(view),
            follow,
            settings: Arc::new(settings),
            keeping: Mutex::default(),
            file: Mutex::new(file),
            written: Mutex::new(written),
            anchors: Mutex::new(anchors),
            links: Mutex::new(links),
            portals: Mutex::new(portals),
            groups: Mutex::new(groups),
        };
        (known, problems)
    }

    /// The view for one question, to be let go soon.
    #[inline]
    pub fn read(&self) -> impl Deref<Target = Arc<View>> + use<F> {
        self.state.read()
    }

    /// The view to keep.
    pub fn view(&self) -> Arc<View> {
        self.state.get()
    }

    /// Changes the view. `edit` gets the newest one, runs under the lock of all changes and must not
    /// call the server. The files follow with [`save`](Self::save).
    pub fn change<R>(&self, edit: impl FnOnce(&mut View) -> R) -> R {
        let changed = self.state.change(&self.follow, |now| {
            let mut next = now.clone();
            let result = edit(&mut next);
            Ok::<_, Infallible>((next, result))
        });
        match changed {
            Ok(result) => result,
            Err(never) => match never {},
        }
    }

    /// The view with all changes, also one that does not count yet because another thread is still busy
    /// with what happens around it.
    fn newest(&self) -> View {
        // An error changes nothing.
        let kept = self.state.change(&self.follow, |now| {
            Err::<(View, Infallible), _>(now.clone())
        });
        match kept {
            Err(view) => view,
            Ok(never) => match never {},
        }
    }

    /// What happens around a change.
    pub const fn follow(&self) -> &F {
        &self.follow
    }

    /// Writes what has changed into the files, and nothing if nothing has. When
    /// this returns, it is on the disk. A damaged file stays as it is, which is an error if there
    /// was something to write. Touches files.
    pub fn save(&self) -> io::Result<()> {
        let mut file = self.file();
        let worlds = file.save(&self.newest());
        self.note_written(&file, worlds.as_ref().err());
        drop(file);
        self.save_names()?;
        worlds
    }

    /// The same without `worlds.toml`, as long as that is damaged. Touches files.
    pub fn save_names(&self) -> io::Result<()> {
        // Each under the lock of its file, so that nobody writes an older state after a newer one.
        let mut file = lock(&self.anchors);
        let anchors = file.save(&self.newest().anchors);
        drop(file);
        let mut file = lock(&self.links);
        let links = file.save(&self.newest().links);
        drop(file);
        let mut file = lock(&self.portals);
        let portals = file.save(self.newest().portals());
        drop(file);
        lock(&self.groups).save(self.newest().groups())?;
        links.and(anchors).and(portals)
    }

    /// Reads one of the files with names again.
    fn renew<T: Kept>(
        &self,
        file: &Mutex<NamesFile<T>>,
        now: impl Fn(&View) -> &All<T>,
        put: impl FnOnce(&mut View, All<T>),
        renewed: &mut Renewed,
    ) {
        let mut file = lock(file);
        // As for the worlds: what the file does not know yet is not taken back.
        if let Err(error) = file.save(now(&self.newest()))
            && error.kind() != ErrorKind::InvalidData
        {
            renewed.worlds.push(Problem::failed(T::FILE, &error));
        }
        let (found, problems) = file.read();
        renewed.worlds.extend(problems);
        self.change(|view| put(view, found));
    }

    /// The worlds as their file has them. Waits for no file.
    pub fn written(&self) -> Written {
        lock(&self.written).clone()
    }

    fn note_written(&self, file: &WorldsFile, error: Option<&io::Error>) {
        *lock(&self.written) = Written {
            entries: file.saved.clone(),
            problem: error.map(ToString::to_string),
        };
    }

    /// The settings with their file, for a page that shows them. After a change there,
    /// [`use_settings`](Self::use_settings) puts them in force.
    pub const fn settings(&self) -> &Arc<Current<Settings>> {
        &self.settings
    }

    /// The settings count from now on as they stand in [`settings`](Self::settings).
    pub fn use_settings(&self) {
        // Under the lock, so that nobody puts older ones in force after newer ones.
        self.change(|view| view.set(self.settings.get()));
    }

    /// Keeps the settings' file as it is now among its last versions, before it is changed. Touches
    /// files.
    pub fn keep_settings(&self) -> Result<(), Vec<Problem>> {
        let failed = |error: io::Error| vec![Problem::failed(settings::FILE, &error)];
        let _one = lock(&self.keeping);
        match text(&self.folder.join(settings::FILE)).map_err(failed)? {
            Some(old) => versions::keep(&self.folder, settings::FILE, &old).map_err(failed),
            None => Ok(()),
        }
    }

    fn file(&self) -> MutexGuard<'_, WorldsFile> {
        lock(&self.file)
    }

    fn renew_worlds(&self, renewed: &mut Renewed) {
        let mut file = self.file();
        // Otherwise the file would seem to take back what it does not know yet. A file that is
        // damaged by now is named below.
        if let Err(error) = file.save(&self.newest())
            && error.kind() != ErrorKind::InvalidData
        {
            renewed.worlds.push(Problem::failed(FILE, &error));
        }
        match file.read() {
            Err(damage) => {
                renewed.worlds.extend(damage);
                self.change(|view| view.is_closed = true);
            }
            Ok(found) => {
                let pairs = differences(&file.saved, &found.entries);
                self.change(|view| {
                    view.is_closed = false;
                    for (before, after) in &pairs {
                        match (before, after) {
                            (_, Some(after)) => view.put_all([Arc::clone(after)]),
                            (Some(before), None) => drop(view.take(&before.key)),
                            (None, None) => {}
                        }
                    }
                });
                renewed.changes = pairs.into_iter().filter_map(told).collect();
                renewed.worlds.extend(found.problems);
                file.saved = found.entries;
                self.note_written(&file, None);
            }
        }
    }
}

impl<F: Follow<View> + Send + Sync> Files for Known<F> {
    fn reload(&self) -> Renewed {
        let mut renewed = Renewed {
            settings: self.settings.reload(),
            ..Renewed::default()
        };
        self.use_settings();
        self.renew_worlds(&mut renewed);
        let put = |view: &mut View, all| view.anchors = all;
        self.renew(&self.anchors, |view| &view.anchors, put, &mut renewed);
        let put = |view: &mut View, all| view.links = all;
        self.renew(&self.links, |view| &view.links, put, &mut renewed);
        let put = |view: &mut View, all| view.change_portals(|portals| *portals = all);
        self.renew(&self.portals, View::portals, put, &mut renewed);
        let put = |view: &mut View, all| view.change_groups(|groups| *groups = all);
        self.renew(&self.groups, View::groups, put, &mut renewed);
        renewed
    }

    fn stored(&self) -> Arc<Settings> {
        self.settings.stored()
    }

    fn configure(&self, key: &str, typed: &str) -> Result<Configured, Vec<Problem>> {
        let at_start = self.put_settings(|now| settings::with(now, key, typed))?;
        let mut all = settings::all(&self.settings.stored()).into_iter();
        let value = all.find(|setting| setting.key == key);
        Ok(Configured {
            value: value.map(|setting| setting.value).unwrap_or_default(),
            is_at_start: at_start.iter().any(|own| own == key),
        })
    }

    fn settle(
        &self,
        edit: &mut dyn FnMut(&Settings) -> Settings,
    ) -> Result<Vec<String>, Vec<Problem>> {
        self.put_settings(|now| Ok(edit(now)))
    }
}

impl<F: Follow<View>> Known<F> {
    /// Puts other settings into the file and in force. Answers those that count only after a restart.
    fn put_settings(
        &self,
        edit: impl FnOnce(&Settings) -> Result<Settings, Vec<Problem>>,
    ) -> Result<Vec<String>, Vec<Problem>> {
        let mut refused = Vec::new();
        // One at a time, so that no change is lost between reading and writing.
        let mut problems = self.settings.change(|settings| {
            let new = edit(settings).and_then(|new| self.keep_settings().map(|()| new));
            match new {
                Ok(new) => *settings = new,
                Err(why) => refused = why,
            }
        });
        problems.extend(refused);
        if !problems.is_empty() {
            return Err(problems);
        }
        self.use_settings();
        let waiting = self.settings.waiting().into_iter();
        Ok(waiting.map(|one| one.key).collect())
    }
}

fn lock<T>(file: &Mutex<T>) -> MutexGuard<'_, T> {
    // Every step leaves the file and what is known about it whole.
    file.lock().unwrap_or_else(PoisonError::into_inner)
}

impl WorldsFile {
    /// Reads the file. Without one there are no worlds yet.
    fn read(&mut self) -> Result<Found, Vec<Problem>> {
        let found = match text(&self.folder.join(FILE)) {
            Ok(text) => read(&text.unwrap_or_default()),
            Err(error) => Err(vec![Problem::failed(FILE, &error)]),
        };
        self.is_damaged = found.is_err();
        found.map_err(|mut problems| {
            problems.push(closed());
            problems
        })
    }

    fn save(&mut self, view: &View) -> io::Result<()> {
        let now: Vec<_> = view
            .worlds()
            .iter()
            .map(|world| Arc::clone(&world.entry))
            .collect();
        let changes = differences(&self.saved, &now);
        if changes.is_empty() {
            return Ok(());
        }
        if self.is_damaged {
            return Err(ErrorKind::InvalidData.into());
        }
        let path = self.folder.join(FILE);
        let old = text(&path)?;
        // Without the file everything has to be written.
        let whole = old.is_none().then(|| differences(&[], &now));
        let new = worlds::write(old.as_deref(), whole.as_deref().unwrap_or(&changes))
            .map_err(|what| io::Error::new(ErrorKind::InvalidData, what))?;
        if old.as_ref() != Some(&new) {
            if let Some(old) = &old {
                versions::keep(&self.folder, FILE, old)?;
            }
            put(&path, old.as_deref(), &new)?;
        }
        self.saved = now;
        Ok(())
    }
}

/// What a [closed](View::is_closed) view means, and what to do about it.
pub fn closed() -> Problem {
    let closed = Message::new("world.file.closed").arg(versions::FOLDER);
    Problem::of(FILE, closed)
}

/// The text of a file, `None` if it is not there.
pub(super) fn text(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Puts a new text in the place of the old one, unless somebody has changed the file meanwhile.
pub(super) fn put(path: &Path, old: Option<&str>, new: &str) -> io::Result<()> {
    // Otherwise a link would be replaced instead of the file it leads to.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mut file = NewFile::beside(&path)?;
    file.write_all(new.as_bytes())?;
    let file = file.finish()?;
    if text(&path)?.as_deref() != old {
        return Err(ErrorKind::ResourceBusy.into());
    }
    file.put(&path)?;
    match path.parent() {
        Some(folder) => RealDisk.flush(folder),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use soulkit::testing::folder;

    use super::super::worlds::What;
    use super::*;
    use crate::name::new_world;
    use crate::view::{Status, WorldNumber};
    use crate::world::Environment;

    const ARENA: &str = "[worlds.arena]\nenvironment = 'normal'\n";

    fn entry(name: &str) -> Entry {
        let (name, key) = new_world(name).unwrap();
        Entry::new(name, key, Environment::Normal)
    }

    fn key(name: &str) -> Key {
        Key::parse(name).unwrap()
    }

    fn set_pvp(known: &Known<()>, name: &str, pvp: bool) {
        let changed =
            known.change(|view| view.edit(&key(name), |entry| entry.properties.play.pvp = pvp));
        assert_eq!(changed, Some(()));
    }

    /// Says when it is busy with a change, and goes on when it may.
    struct Busy(mpsc::SyncSender<()>, Mutex<mpsc::Receiver<()>>);

    impl Follow<View> for Busy {
        fn before(&self, _: &View) {
            self.0.send(()).unwrap();
            lock(&self.1).recv().unwrap();
        }

        fn after(&self, _: &View) {}
    }

    #[test]
    fn what_is_saved_has_a_change_that_does_not_count_yet() {
        let folder = folder("known-newest");
        let (says, hears) = mpsc::sync_channel(0);
        let (lets, may) = mpsc::channel();
        let (known, _) = Known::open(folder.clone(), Busy(says, Mutex::new(may)));
        std::thread::scope(|scope| {
            scope.spawn(|| known.change(|view| view.put(entry("first"))));
            hears.recv().unwrap();
            known.change(|view| view.put(entry("second")));
            assert!(known.view().worlds().is_empty());
            known.save().unwrap();
            let file = fs::read_to_string(folder.join(FILE)).unwrap();
            assert!(file.contains("[worlds.second]"), "{file}");
            lets.send(()).unwrap();
            hears.recv().unwrap();
            lets.send(()).unwrap();
        });
    }

    #[test]
    fn what_changes_is_there_after_the_next_start() {
        let folder = folder("known-start");
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems, []);
        known.save().unwrap();
        assert!(!folder.join(FILE).exists());
        known.change(|view| view.put_all([entry("Arena"), entry("b")]));
        known.save().unwrap();
        set_pvp(&known, "arena", false);
        known.save().unwrap();
        let written = fs::read_to_string(folder.join(FILE)).unwrap();
        known.save().unwrap();

        let (again, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems, []);
        let (one, other) = (known.view(), again.view());
        let entries = |view: &View| -> Vec<_> {
            view.worlds()
                .iter()
                .map(|world| world.entry.clone())
                .collect()
        };
        assert_eq!(entries(&one), entries(&other));
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), written);
        // One for each change of the file, and none for nothing.
        assert!(folder.join("versions/worlds.1.toml").exists());
        assert!(!folder.join("versions/worlds.2.toml").exists());
    }

    #[test]
    fn edits_by_hand_and_by_commands_meet() {
        let folder = folder("known-edits");
        fs::write(
            folder.join(FILE),
            format!("{ARENA}[worlds.b]\nenvironment = 'nether'\n"),
        )
        .unwrap();
        let (known, _) = Known::open(folder.clone(), ());
        let number = WorldNumber {
            index: 1,
            generation: 1,
        };
        known.change(|view| view.set_status(&key("arena"), Status::Open(number)));
        // Not written yet when somebody edits the file.
        set_pvp(&known, "arena", false);
        let edited =
            format!("# mine\n{ARENA}hunger = false\n[worlds.c]\nenvironment = 'the_end'\n");
        fs::write(folder.join(FILE), edited).unwrap();

        let renewed = known.reload();
        assert_eq!((renewed.settings, renewed.worlds), (vec![], vec![]));
        let told: Vec<_> = renewed
            .changes
            .iter()
            .map(|one| (&*one.name, &one.what))
            .collect();
        let hunger = What::Lines(vec!["hunger".to_owned()]);
        assert_eq!(
            told,
            [("arena", &hunger), ("b", &What::Gone), ("c", &What::New)]
        );
        let view = known.view();
        let arena = view.at(number).unwrap();
        let play = &arena.entry.properties.play;
        assert!(!play.pvp && !play.hunger && view.worlds().len() == 2);
        let text = fs::read_to_string(folder.join(FILE)).unwrap();
        assert!(
            text.starts_with("# mine\n") && text.contains("pvp = false"),
            "{text}"
        );
        assert_eq!(known.reload().changes, []);
    }

    #[test]
    fn a_damaged_file_closes_everything_and_is_never_written() {
        let folder = folder("known-damaged");
        let damaged = "[worlds.arena\nenvironment = 'normal'\n";
        fs::write(folder.join(FILE), damaged).unwrap();
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!((problems.len(), problems[0].line), (2, Some(1)));
        assert!(known.read().is_closed);
        // What the server itself has loaded comes in all the same.
        known.change(|view| view.put(entry("world")));
        assert_eq!(known.save().unwrap_err().kind(), ErrorKind::InvalidData);
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), damaged);
        assert_eq!(known.reload().worlds.len(), 2);

        fs::write(folder.join(FILE), ARENA).unwrap();
        assert_eq!(known.reload().worlds, []);
        let view = known.view();
        assert!(!view.is_closed && view.get(&key("arena")).is_some());
        known.save().unwrap();
        assert!(
            fs::read_to_string(folder.join(FILE))
                .unwrap()
                .contains("[worlds.world]")
        );

        // Damaged while the server runs: what is known stays, the file as well.
        fs::write(folder.join(FILE), damaged).unwrap();
        set_pvp(&known, "arena", false);
        assert_eq!(known.save().unwrap_err().kind(), ErrorKind::InvalidData);
        assert_eq!(known.reload().worlds.len(), 2);
        let view = known.view();
        assert!(view.is_closed && view.worlds().len() == 2);
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), damaged);
    }

    #[test]
    fn a_setting_is_set_in_the_file_and_in_force() {
        let folder = folder("known-configure");
        let (known, _) = Known::open(folder.clone(), ());
        let set = known
            .configure("command.resolve-alias-name", "false")
            .unwrap();
        assert_eq!((&*set.value, set.is_at_start), ("false", false));
        assert!(!known.read().settings.command.resolve_alias_name);
        let set = known.configure("commands.extra-names", "welten").unwrap();
        assert_eq!((&*set.value, set.is_at_start), ("[\"welten\"]", true));
        assert!(
            known
                .configure("command.resolve-alias-name", "maybe")
                .is_err()
        );
        let text = fs::read_to_string(folder.join(settings::FILE)).unwrap();
        assert!(text.contains("resolve-alias-name = false"), "{text}");
        // It waits for a restart, which is no mistake.
        assert_eq!(
            known.read().settings.commands.extra_names,
            [] as [String; 0]
        );
        assert_eq!(known.stored().commands.extra_names, ["welten"]);
        let told = known.reload().settings;
        assert!(told.len() == 1 && told[0].is_notice(), "{told:?}");
        assert!(folder.join("versions/config.2.toml").exists());

        fs::write(folder.join(settings::FILE), "command = 5\n").unwrap();
        assert_ne!(known.reload().settings, []);
        assert!(!known.read().settings.command.resolve_alias_name);
    }
}
