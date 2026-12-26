//! The folders of the original and its add-ons.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use soulkit::files::Problem;
use soulkit::foreign::{Entry, Foreign, Value};
use soulkit::message::Message;

use super::Taken;
use super::worlds::OldWorld;
use crate::name::Key;
use crate::settings::Settings;
use crate::view::View;
use crate::work::{Around, Facts};

/// The folders of its parts.
pub(super) const CORE: &str = "Multiverse-Core";
pub(super) const PORTALS: &str = "Multiverse-Portals";
pub(super) const NETHER_PORTALS: &str = "Multiverse-NetherPortals";
pub(super) const INVENTORIES: &str = "Multiverse-Inventories";
const SIGN_PORTALS: &str = "Multiverse-SignPortals";
/// The file without which nobody knows which worlds the others mean.
const WORLDS: &str = "worlds.yml";

/// What the files say.
#[derive(Debug)]
pub struct Old {
    folder: PathBuf,
    pub(super) worlds: Vec<OldWorld>,
    /// Which world a name in its files means, by the name in small letters.
    names: HashMap<String, Key>,
    pub(super) anchors: Foreign,
    pub(super) links: Foreign,
    pub(super) portals: Foreign,
    pub(super) groups: Foreign,
    /// The settings of each part.
    pub(super) core: Foreign,
    pub(super) portal_options: Foreign,
    pub(super) link_options: Foreign,
    pub(super) inventory_options: Foreign,
    /// What is told before everything else.
    notes: Vec<Problem>,
}

/// What lies in the place of a world.
#[derive(Clone, Debug, Default)]
pub struct Ground {
    /// Why there is no such world; `None` if there is one.
    pub missing: Option<Message>,
    /// What its files say about it.
    pub facts: Facts,
    /// Whether the server's own settings name it, so that it is loaded at every start.
    pub is_configured: bool,
}

/// The same for all worlds of the files.
pub type Grounds = BTreeMap<Key, Ground>;

/// The first of these places that has the folders of the original, or is one of them. Touches files.
pub fn find(places: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    let has = |path: &Path| path.join(CORE).join(WORLDS).is_file();
    places.into_iter().find_map(|path| {
        if has(&path) {
            return Some(path);
        }
        // Somebody has named the folder of the main part.
        let above = path.join("..");
        (path.join(WORLDS).is_file() && has(&above)).then_some(above)
    })
}

/// A file as text; empty if there is none.
fn yaml(folder: &Path, part: &str, file: &str) -> Result<Foreign, Box<Problem>> {
    let shown = format!("{part}/{file}");
    let text = match fs::read_to_string(folder.join(part).join(file)) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(Box::new(Problem::failed(shown, &error))),
    };
    Foreign::read(&shown, &text)
}

impl Old {
    /// Reads the folders. `level` is what the folder of the main world is called: the names of its Nether
    /// and its End come from it. An error means that the rest would be misunderstood. Touches files.
    pub fn open(folder: &Path, level: &str) -> Result<Self, Vec<Problem>> {
        let mut stops = Vec::new();
        let mut notes = Vec::new();
        let mut needed = |part, file| {
            yaml(folder, part, file).unwrap_or_else(|problem| {
                stops.push(*problem);
                Foreign::default()
            })
        };
        let worlds = needed(CORE, WORLDS);
        // Without one of the groups its players would get what belongs to single worlds.
        let groups = needed(INVENTORIES, "groups.yml");
        let inventory_options = needed(INVENTORIES, "config.yml");
        let mut read = |part, file| {
            yaml(folder, part, file).unwrap_or_else(|problem| {
                notes.push(*problem);
                let what = Message::new("moving.import.skipped");
                notes.push(Problem::of(format!("{part}/{file}"), what));
                Foreign::default()
            })
        };
        let anchors = read(CORE, "anchors.yml");
        let core = read(CORE, "config.yml");
        let portals = read(PORTALS, "portals.yml");
        let portal_options = read(PORTALS, "config.yml");
        let links = read(NETHER_PORTALS, "links.yml");
        let link_options = read(NETHER_PORTALS, "config.yml");
        if folder.join(SIGN_PORTALS).is_dir() {
            let what = Message::new("moving.import.signs");
            notes.push(Problem::of(SIGN_PORTALS, what));
        }
        let mut old = Self {
            folder: folder.to_owned(),
            worlds: Vec::new(),
            names: HashMap::new(),
            anchors: anchors.part("anchors"),
            links,
            portals: portals.part("portals"),
            groups: groups.part("groups"),
            core,
            portal_options,
            link_options,
            inventory_options,
            notes,
        };
        for (end, key) in [
            ("", "overworld"),
            ("_nether", "the_nether"),
            ("_the_end", "the_end"),
        ] {
            let name = format!("{level}{end}").to_lowercase();
            old.names.extend(Key::parse(key).map(|key| (name, key)));
        }
        if let Err(problem) = old.read_worlds(&worlds) {
            stops.push(*problem);
        }
        if stops.is_empty() {
            Ok(old)
        } else {
            Err(stops)
        }
    }

    fn read_worlds(&mut self, file: &Foreign) -> Result<(), Box<Problem>> {
        for Entry { key, line, value } in file.entries() {
            let is_table = matches!(value, Value::Map(_));
            if key == "worlds" && is_table {
                let what = Message::new("moving.import.old-version");
                return Err(Box::new(file.problem(key, *line, what)));
            }
            if key == "version" && !is_table {
                continue;
            }
            let found = is_table.then(|| self.key(key)).flatten();
            let Some(own) = found else {
                let what = Message::new("moving.import.not-a-world");
                self.notes.push(file.problem(key, *line, what));
                continue;
            };
            let part = file.part(key);
            let name = part.get(&["read-only", "legacy-world-name"]);
            let name = name.and_then(Value::text).filter(|name| !name.is_empty());
            // Files of earlier versions have the name itself as the key.
            let name = name.unwrap_or_else(|| key.strip_prefix("minecraft:").unwrap_or(key));
            self.names.insert(name.to_lowercase(), own.clone());
            self.worlds.push(OldWorld {
                key: own,
                name: name.into(),
                line: *line,
                part,
            });
        }
        Ok(())
    }

    /// The folder with those of all parts.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The world a name means, whether there is one or not.
    pub fn key(&self, name: &str) -> Option<Key> {
        let known = self.names.get(&name.to_lowercase());
        known.cloned().or_else(|| Key::parse(name))
    }

    /// Whether it has kept inventories.
    pub fn has_players(&self) -> bool {
        let folder = self.folder.join(INVENTORIES);
        folder.join("worlds").is_dir() || folder.join("groups").is_dir()
    }

    /// What lies where its worlds should be. Touches files.
    pub fn look(&self, around: &Around<'_>) -> Grounds {
        let view = around.server.view();
        let ground = |world: &OldWorld| {
            let is_open = view
                .get(&world.key)
                .is_some_and(crate::view::World::is_open);
            let facts = around.facts(&world.key, &world.name);
            let (facts, missing) = match facts {
                Ok(facts) => (facts, None),
                // It is there, whatever its files look like.
                Err(_) if is_open => (Facts::default(), None),
                Err(why) => (Facts::default(), Some(why)),
            };
            let ground = Ground {
                missing,
                facts,
                is_configured: around.server.is_configured(&world.key),
            };
            (world.key.clone(), ground)
        };
        self.worlds.iter().map(ground).collect()
    }

    /// Brings everything but the settings into a view. What does not come over goes to `lost`.
    pub fn fill(&self, view: &mut View, grounds: &Grounds, lost: &mut Vec<Problem>) -> Taken {
        lost.extend(self.notes.iter().cloned());
        // Each part needs the ones before it.
        Taken {
            worlds: self.fill_worlds(view, grounds, lost),
            anchors: self.fill_anchors(view, lost),
            links: self.fill_links(view, lost),
            portals: self.fill_portals(view, lost),
            groups: self.fill_groups(view, lost),
        }
    }

    /// Our settings as its files have them, on top of those that are there.
    pub fn settings(&self, now: &Settings, lost: &mut Vec<Problem>) -> Settings {
        self.options(now, lost)
    }
}

/// Something that is there already and is not the same.
pub(super) fn own() -> Message {
    Message::new("moving.import.own")
}
