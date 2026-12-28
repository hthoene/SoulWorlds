//! Moving over from Multiverse, and players from the files of other servers.
//!
//! ```mermaid
//! flowchart LR
//!     look["read and compare"] --> put["settings, worlds, groups: in force and on the disk"]
//!     put --> open["load new worlds"] --> players["the players, one by one"]
//!     look -- "--dry-run" --> tell["the same report"]
//! ```
//!
//! Until the players begin, typing the same again goes on where it has stopped. Their import stands in
//! a file as long as it is not over, and the next start goes on with it.

mod report;
mod waits;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{fs, io};

use soulkit::command::Sender;
use soulkit::files::{self, Problem};
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::plugins;
use soulkit_server::trouble;
use soulworlds_commands::{Asker, Moving};
use soulworlds_core::import::{Grounds, Old, Unfinished, changed, find};
use soulworlds_core::name::Key;
use soulworlds_core::store::Files as _;
use soulworlds_core::view::View;

pub use self::report::{FILE as REPORT, Report};
pub use self::waits::Waits;
use crate::players::{DataFiles, Pass, Players, Source};
use crate::works::{self, Works};

/// The folder for what is unfinished, and the import of players in it.
pub const FOLDER: &str = "import";
const PLAYERS: &str = "unfinished.toml";
/// So many things that do not come over are named in the answer. The report has all.
const NAMED: usize = 15;
/// The ids of the plugins somebody moves over from, in small letters without signs.
const ORIGINAL: [&str; 5] = [
    "multiversecore",
    "multiverseinventories",
    "multiversenetherportals",
    "multiverseportals",
    "multiversesignportals",
];

/// Clones share it.
#[derive(Clone, Debug)]
pub struct Moves(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    works: Works,
    players: Players,
    waits: Waits,
    /// The folder of the plugin.
    folder: PathBuf,
    /// Whether one is on its way.
    is_busy: Arc<AtomicBool>,
}

/// One is on its way as long as this is there.
#[derive(Debug)]
pub struct Busy(Arc<AtomicBool>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// The lines about things that do not come over, or only in part.
fn losses(lost: &[Problem]) -> Vec<Message> {
    lost.iter().map(Problem::message).collect()
}

fn failed(file: &str, why: &io::Error) -> Message {
    Problem::failed(file, why).message()
}

impl Moves {
    /// Nothing is on its way yet.
    pub fn new(works: Works, players: Players, waits: Waits, folder: PathBuf) -> Self {
        Self(Arc::new(Shared {
            works,
            players,
            waits,
            folder,
            is_busy: Arc::default(),
        }))
    }

    /// What waits for worlds.
    pub fn waits(&self) -> &Waits {
        &self.0.waits
    }

    /// Takes over what a folder has. Beside the tick only.
    pub fn take_over(&self, what: Moving, asker: Asker) -> Result<Vec<Message>, Message> {
        if self.view().is_closed {
            return Err(Message::new("moving.closed"));
        }
        if self.0.is_busy.swap(true, Ordering::AcqRel) {
            return Err(Message::new("moving.busy"));
        }
        let busy = Busy(Arc::clone(&self.0.is_busy));
        match what {
            Moving::Multiverse { folder, only_shows } => {
                self.multiverse(folder.as_deref(), only_shows, asker, busy)
            }
            Moving::PlayerData {
                world,
                folder,
                replaces,
            } => self.player_data(world, folder.as_deref(), replaces, asker, busy),
        }
    }

    fn view(&self) -> Arc<View> {
        self.0.works.worlds().view()
    }

    fn multiverse(
        &self,
        typed: Option<&str>,
        only_shows: bool,
        asker: Asker,
        busy: Busy,
    ) -> Result<Vec<Message>, Message> {
        if let Some(id) = original() {
            return Err(Message::new("moving.migrate.running").arg(Message::text(id)));
        }
        let folder = self.folder_of(typed)?;
        let level = self.0.works.level_name();
        let old = match Old::open(&folder, &level) {
            Ok(old) => old,
            Err(problems) => {
                let mut lines = losses(&problems);
                lines.push(Message::new("moving.migrate.stopped").tone(Tone::Error));
                return Ok(lines);
            }
        };
        let grounds = self.0.works.look_at(&old);
        let mut lost = Vec::new();
        let before = self.view();
        let settings = old.settings(&before.settings, &mut lost);
        let names = changed(&before.settings, &settings);
        let mut at_start = Vec::new();
        let (taken, after) = if only_shows {
            let mut view = View::clone(&before);
            view.set(Arc::new(settings));
            let taken = old.fill(&mut view, &grounds, &mut lost);
            (taken, Arc::new(view))
        } else {
            // Before the worlds, so that nobody comes to one under other rules.
            if !names.is_empty() {
                let put = self
                    .0
                    .works
                    .settle(&mut |now| old.settings(now, &mut Vec::new()));
                match put {
                    Ok(waiting) => at_start = waiting,
                    Err(problems) => {
                        let mut lines = losses(&problems);
                        lines.push(Message::new("moving.migrate.stopped").tone(Tone::Error));
                        return Ok(lines);
                    }
                }
            }
            let worlds = self.0.works.worlds();
            let taken = worlds.change_for(Some(asker.sender), |view| {
                old.fill(view, &grounds, &mut lost)
            });
            worlds.save().map_err(|why| failed("worlds.toml", &why))?;
            let view = self.view();
            let waits = self.0.waits.add(&old, &view);
            waits.map_err(|why| failed(FOLDER, &why))?;
            (taken, view)
        };

        let mut lines = vec![
            Message::new("moving.migrate.title").arg(Message::text(folder.display().to_string())),
        ];
        let counts = taken.told();
        lines.extend(counts.map(|(text, count)| Message::new(text).arg(count)));
        if !names.is_empty() {
            let line = Message::new("moving.migrate.settings").arg(names.len());
            lines.push(line.arg(Message::text(names.join(", "))));
        }
        if lines.len() == 1 {
            lines.push(Message::new("moving.migrate.nothing"));
        }
        if !at_start.is_empty() {
            let keys = Message::text(at_start.join(", "));
            lines.push(Message::new("admin.restart").arg(keys).tone(Tone::Quiet));
        }
        lines.extend(superfluous(&grounds, &after));
        let has_players = old.has_players();
        if has_players && !after.has_inventories {
            let what = Message::new("moving.migrate.no-inventories");
            lost.push(Problem::of("Multiverse-Inventories", what));
        }
        let report = Report::new(self.0.works.worlds().clone(), &self.0.folder);
        let mut whole = lines.clone();
        whole.extend(losses(&lost));
        report.begin(&whole).map_err(|why| failed(REPORT, &why))?;
        lines.extend(shortened(&lost));

        if !only_shows {
            // The new worlds are there for whoever is taken into one.
            self.0.works.look_again();
        }
        if has_players && after.has_inventories {
            let unfinished = Unfinished {
                number: works::now(),
                folder,
                world: None,
                replaces: false,
            };
            let shown = only_shows.then_some(after);
            self.begin(&unfinished, Files::Old(&old), report, asker, (shown, busy))?;
            lines.push(Message::new("moving.players.follow").arg(REPORT));
        } else {
            lines.push(Message::new("moving.migrate.report").arg(REPORT));
        }
        if only_shows {
            lines.push(Message::new("moving.migrate.only-shown"));
        } else {
            lines.push(Message::new("moving.migrate.permissions").tone(Tone::Quiet));
        }
        Ok(lines)
    }

    fn player_data(
        &self,
        world: Key,
        typed: Option<&str>,
        replaces: bool,
        asker: Asker,
        busy: Busy,
    ) -> Result<Vec<Message>, Message> {
        let view = self.view();
        if !view.has_inventories {
            return Err(Message::new("moving.migrate.no-inventories"));
        }
        let folder = match typed {
            Some(typed) => PathBuf::from(typed),
            None => self
                .0
                .works
                .folder_of(&world)
                .ok_or_else(|| Message::new("moving.import.not-a-world"))?,
        };
        let shown = Message::text(folder.display().to_string());
        let files = DataFiles::open(&folder, &world, &view)
            .ok_or_else(|| Message::new("moving.playerdata.no-files").arg(shown.clone()))?;
        let unfinished = Unfinished {
            number: works::now(),
            folder,
            world: Some(world),
            replaces,
        };
        let title = Message::new("moving.migrate.title").arg(shown);
        let report = Report::new(self.0.works.worlds().clone(), &self.0.folder);
        report
            .begin(std::slice::from_ref(&title))
            .map_err(|why| failed(REPORT, &why))?;
        self.begin(&unfinished, Files::Data(files), report, asker, (None, busy))?;
        Ok(vec![
            title,
            Message::new("moving.players.follow").arg(REPORT),
        ])
    }

    /// Begins with the players, or only counts what would come if a view to look at is given.
    fn begin(
        &self,
        unfinished: &Unfinished,
        files: Files<'_>,
        report: Report,
        asker: Asker,
        (shown, busy): (Option<Arc<View>>, Busy),
    ) -> Result<(), Message> {
        let view = shown.clone().unwrap_or_else(|| self.view());
        let mut lost = Vec::new();
        let source = match files {
            Files::Old(old) => Source::Old(old.shelves(&view, &mut lost)),
            Files::Data(files) => Source::Data(files),
        };
        let identity = unfinished.world.as_ref().and_then(|key| view.get(key));
        let import = unfinished.import(identity.and_then(|world| world.entry.identity));
        let file = self.unfinished();
        let is_shown = shown.is_some();
        let pass = Pass::new(source, import, shown, report, asker, &mut lost);
        pass.report().add(&losses(&lost));
        if is_shown {
            self.0.players.import(Arc::new(pass), move || drop(busy));
            return Ok(());
        }
        files::write(&file, unfinished.to_text().as_bytes())
            .map_err(|why| failed(PLAYERS, &why))?;
        self.follow(pass, busy);
        Ok(())
    }

    fn follow(&self, pass: Pass, busy: Busy) {
        let file = self.unfinished();
        self.0.players.import(Arc::new(pass), move || {
            // As long as it is there the next start does it all once more, which changes nothing.
            if let Err(why) = fs::remove_file(&file) {
                trouble::note("the end of an import", &why);
            }
            drop(busy);
        });
    }

    fn unfinished(&self) -> PathBuf {
        self.0.folder.join(FOLDER).join(PLAYERS)
    }

    /// Goes on with the players an earlier run has not finished. Before anybody can join.
    pub fn resume(&self) {
        let file = self.unfinished();
        let text = match fs::read_to_string(&file) {
            Ok(text) => text,
            Err(why) if why.kind() == io::ErrorKind::NotFound => return,
            Err(why) => return self.cannot_resume(&failed(PLAYERS, &why)),
        };
        let resumed = Unfinished::read(&text).and_then(|unfinished| self.go_on(&unfinished));
        if let Err(why) = resumed {
            self.cannot_resume(&why);
        }
    }

    fn cannot_resume(&self, why: &Message) {
        let line = Message::new("moving.players.not-resumed").arg(why.clone());
        let line = line.arg(format!("{FOLDER}/{PLAYERS}"));
        let line = line.tone(Tone::Error);
        self.0.works.worlds().tell(Sender::Console, line);
    }

    fn go_on(&self, unfinished: &Unfinished) -> Result<(), Message> {
        let view = self.view();
        if view.is_closed || !view.has_inventories {
            return Err(Message::new("moving.migrate.no-inventories"));
        }
        // What is wrong stands in the report already.
        let mut known = Vec::new();
        let source = match &unfinished.world {
            None => {
                let old = Old::open(&unfinished.folder, &self.0.works.level_name());
                let first = |all: Vec<Problem>| all.first().map(Problem::message);
                let old = old.map_err(|all| first(all).unwrap_or_else(|| Message::text("")))?;
                Source::Old(old.shelves(&view, &mut known))
            }
            Some(world) => {
                let files = DataFiles::open(&unfinished.folder, world, &view);
                let shown = Message::text(unfinished.folder.display().to_string());
                let none = || Message::new("moving.playerdata.no-files").arg(shown);
                Source::Data(files.ok_or_else(none)?)
            }
        };
        let identity = unfinished.world.as_ref().and_then(|key| view.get(key));
        let import = unfinished.import(identity.and_then(|world| world.entry.identity));
        let worlds = self.0.works.worlds().clone();
        let report = Report::new(worlds, &self.0.folder);
        let pass = Pass::new(
            source,
            import,
            None,
            report,
            Sender::Console.into(),
            &mut known,
        );
        self.0.is_busy.store(true, Ordering::Release);
        let line = Message::new("moving.players.resumed");
        self.0.works.worlds().tell(Sender::Console, line);
        self.follow(pass, Busy(Arc::clone(&self.0.is_busy)));
        Ok(())
    }

    /// The folder with those of the original: beside ours, or the one that was typed.
    fn folder_of(&self, typed: Option<&str>) -> Result<PathBuf, Message> {
        let plugins = self.0.folder.parent().map(Path::to_owned);
        let mut places = Vec::new();
        match typed {
            Some(typed) => {
                places.extend(plugins.as_ref().map(|plugins| plugins.join(typed)));
                places.push(PathBuf::from(typed));
            }
            None => places.extend(plugins.clone()),
        }
        find(places).ok_or_else(|| {
            let shown = typed.map_or_else(
                || plugins.unwrap_or_default().display().to_string(),
                str::to_owned,
            );
            Message::new("moving.migrate.no-folder").arg(Message::text(shown))
        })
    }
}

/// What the players come from.
enum Files<'a> {
    Old(&'a Old),
    Data(DataFiles),
}

/// The original, if it runs on this server: then it writes its files and exchanges inventories.
fn original() -> Option<String> {
    let all = plugins().unwrap_or_default().into_iter();
    all.map(|(id, _)| id).find(|id| {
        let id = id.chars().filter(char::is_ascii_alphanumeric);
        let id: String = id.map(|sign| sign.to_ascii_lowercase()).collect();
        ORIGINAL.contains(&&*id)
    })
}

/// The worlds that the server's own settings need not name any more.
fn superfluous(grounds: &Grounds, view: &View) -> Option<Message> {
    let own = grounds.iter().filter(|(key, ground)| {
        // The server cannot do without these.
        let is_own = ["overworld", "the_nether", "the_end"].contains(&key.short());
        ground.is_configured && !is_own && view.get(key).is_some()
    });
    let own: Vec<_> = own.map(|(key, _)| key.as_str()).collect();
    (!own.is_empty())
        .then(|| Message::new("moving.migrate.extra-worlds").arg(Message::text(own.join(", "))))
}

/// The first things that do not come over.
fn shortened(lost: &[Problem]) -> Vec<Message> {
    let mut lines = losses(&lost[..lost.len().min(NAMED)]);
    if !lines.is_empty() {
        lines.insert(0, Message::new("moving.migrate.lost").arg(lost.len()));
    }
    if lost.len() > NAMED {
        lines.push(Message::new("moving.migrate.more-lost").arg(lost.len() - NAMED));
    }
    lines
}
