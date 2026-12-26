//! What players have had there: a file for each player and world or group, by the name of the player.
//!
//! | Module | For |
//! |---|---|
//! | `profile` | such a file |
//! | `item`, `snbt` | an item in one of the two forms it can have there |

mod item;
mod profile;
mod snbt;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::uuid;

use super::old::{INVENTORIES, Old};
use crate::carried::{Brought, Goods, Then};
use crate::group::{Mode, Owner, Share, Shares, Wants, Whose};
use crate::name::Key;
use crate::view::View;

pub use profile::Places;

/// Larger files are not read. One with full inventories of books has a few megabytes.
const LARGEST: u64 = 64 << 20;
const NAMES: &str = "playernames.json";
const PLAYERS: &str = "players";
const JSON: &str = ".json";

/// A folder with files of players.
#[derive(Clone, Debug)]
struct Shelf {
    path: PathBuf,
    /// It, for messages.
    shown: String,
    owner: Owner,
    shares: Shares,
}

/// Somebody the files know.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Person {
    /// The UUID.
    pub id: u128,
    /// The name, as the files are called.
    pub name: Box<str>,
}

/// All of it.
#[derive(Clone, Debug)]
pub struct Shelves {
    root: PathBuf,
    all: Vec<Shelf>,
    has_modes: bool,
    /// Which world a name means.
    worlds: HashMap<String, Then>,
}

impl Old {
    /// Where the inventories lie that belong to worlds and groups of a view. Those of others go to
    /// `lost`. Touches files.
    pub fn shelves(&self, view: &View, lost: &mut Vec<Problem>) -> Shelves {
        let root = self.folder().join(INVENTORIES);
        let mut all = Vec::new();
        for (kind, find) in [
            ("groups", group as fn(&Self, &View, &str) -> _),
            ("worlds", world),
        ] {
            let shown = format!("{INVENTORIES}/{kind}");
            for name in names(&root.join(kind), &shown, lost) {
                let shown = format!("{shown}/{name}");
                match find(self, view, &name) {
                    // Everything is shared with its group, so nobody would read it.
                    Some((_, Shares::NONE)) => {}
                    Some((owner, shares)) => all.push(Shelf {
                        path: root.join(kind).join(&name),
                        shown,
                        owner,
                        shares,
                    }),
                    None => {
                        let what = Message::new("moving.players.no-owner");
                        lost.push(Problem::of(shown, what));
                    }
                }
            }
        }
        let worlds = self.worlds.iter().filter_map(|world| {
            let own = view.get(&world.key)?;
            let then = Then {
                identity: own.entry.identity,
                key: world.key.clone(),
            };
            Some((world.name.to_lowercase(), then))
        });
        Shelves {
            root,
            all,
            has_modes: self.has_modes(),
            worlds: worlds.collect(),
        }
    }
}

/// The names in a folder, in order; none if there is none.
fn names(folder: &Path, shown: &str, lost: &mut Vec<Problem>) -> Vec<String> {
    let read = fs::read_dir(folder).and_then(|all| {
        let names = all.map(|one| Ok(one?.file_name().to_string_lossy().into_owned()));
        names.collect::<Result<Vec<_>, std::io::Error>>()
    });
    let mut names = read.unwrap_or_else(|error| {
        if error.kind() != ErrorKind::NotFound {
            lost.push(Problem::failed(shown, &error));
        }
        Vec::new()
    });
    names.sort_unstable();
    names
}

/// What a group shares and what is switched on.
fn group(_: &Old, view: &View, name: &str) -> Option<(Owner, Shares)> {
    let group = view.groups().find(name)?;
    let there = Shares::usual() | view.settings.inventories.share_handling.active();
    let shares = (group.shares & there) - group.disabled;
    Some((Owner::Group(group.number), shares))
}

/// What a world has for itself.
fn world(old: &Old, view: &View, name: &str) -> Option<(Owner, Shares)> {
    let entry = &view.get(&old.key(name)?)?.entry;
    let owner = Owner::World(entry.identity?);
    let wants = view.wants_of(&entry.name, &entry.key, entry.identity);
    let own = wants.parts().iter().find(|(one, _)| *one == owner);
    Some((owner, own.map_or(Shares::NONE, |(_, shares)| *shares)))
}

impl Shelves {
    /// Everybody the files know, by UUID. A file nobody can be found for goes to `lost`. Touches files.
    pub fn people(&self, lost: &mut Vec<Problem>) -> Vec<Person> {
        let shown = format!("{INVENTORIES}/{NAMES}");
        let known = match json(&self.root.join(NAMES)) {
            Ok(known) => known,
            Err(what) => {
                lost.push(Problem::of(shown, what));
                None
            }
        };
        let mut people: BTreeMap<u128, Box<str>> = BTreeMap::new();
        for (id, name) in known.iter().filter_map(Value::as_object).flatten() {
            if let (Some(id), Some(name)) = (uuid::read(id), name.as_str()) {
                people.insert(id, name.into());
            }
        }
        // Whoever is missing there has a file of their own that says it.
        let shown = format!("{INVENTORIES}/{PLAYERS}");
        for file in names(&self.root.join(PLAYERS), &shown, lost) {
            let id = file.strip_suffix(JSON).and_then(uuid::read);
            if let Some(id) = id.filter(|id| !people.contains_key(id))
                && let Ok(Some(own)) = json(&self.root.join(PLAYERS).join(&file))
                && let Some(name) = own["playerData"]["lastKnownName"].as_str()
            {
                people.insert(id, name.into());
            }
        }
        let found: HashSet<&str> = people.values().map(|name| &**name).collect();
        for shelf in &self.all {
            let mut count = 0;
            let files = names(&shelf.path, &shelf.shown, lost);
            for name in files.iter().filter_map(|file| file.strip_suffix(JSON)) {
                if !found.contains(name) {
                    count += 1;
                    if count <= MOST_NAMED {
                        let what = Message::new("moving.players.nobody");
                        lost.push(Problem::of(format!("{}/{name}{JSON}", shelf.shown), what));
                    }
                }
            }
            if count > MOST_NAMED {
                let what = Message::new("moving.players.more-nobody").arg(count - MOST_NAMED);
                lost.push(Problem::of(shelf.shown.clone(), what));
            }
        }
        let person = |(id, name)| Person { id, name };
        people.into_iter().map(person).collect()
    }

    /// Reads what somebody has. `usual` is the world the server has saved with them, for whoever has no
    /// last world, and `mode` their game mode if each has sets of its own here. Touches files.
    pub fn read(
        &self,
        person: &Person,
        (usual, mode): (Option<&Key>, Option<Mode>),
        view: &View,
        goods: &mut dyn Goods,
        lost: &mut Vec<Problem>,
    ) -> Brought {
        let file = format!("{}{JSON}", uuid::write(person.id));
        let shown = format!("{INVENTORIES}/{PLAYERS}/{file}");
        let own = json(&self.root.join(PLAYERS).join(&file)).unwrap_or_else(|what| {
            lost.push(Problem::of(&*shown, what));
            None
        });
        let own = own
            .map(|mut own| own["playerData"].take())
            .unwrap_or_default();
        if own["loadOnLogin"].as_bool() == Some(true) {
            let what =
                Message::new("moving.players.load-on-login").arg(Message::text(&*person.name));
            lost.push(Problem::of(shown, what));
        }
        let last = own["lastWorld"].as_str().map(str::to_lowercase);
        let last = last.and_then(|last| self.worlds.get(&last));
        let last = last.map(|last| &last.key).or(usual);
        // What is in use there the server has itself, and newer.
        let live = last.and_then(|last| view.get(last)).map(|world| {
            let entry = &world.entry;
            view.wants_of(&entry.name, &entry.key, entry.identity)
        });
        let live = live.iter().flat_map(Wants::parts);
        let live = live.map(|(owner, shares)| {
            let shares = *shares - Shares::of(&[Share::LastLocation]);
            (
                Whose {
                    owner: *owner,
                    mode,
                },
                shares,
            )
        });
        let mut brought = Brought::new(live.collect());
        let places = Places(&self.worlds);
        for shelf in &self.all {
            let file = format!("{}{JSON}", person.name);
            let shown = format!("{}/{file}", shelf.shown);
            let read = json(&shelf.path.join(file)).and_then(|own| match own {
                Some(Value::Object(own)) => Ok(own),
                Some(_) => Err(Message::new("moving.players.damaged")),
                None => Ok(serde_json::Map::new()),
            });
            let profiles = match read {
                Ok(profiles) => profiles,
                Err(what) => {
                    lost.push(Problem::of(shown, what));
                    continue;
                }
            };
            let mut found = Vec::new();
            for (name, profile) in &profiles {
                let Some(own) = profile::mode(name) else {
                    let what = Message::new("common.foreign.unknown");
                    lost.push(Problem {
                        key: name.clone(),
                        ..Problem::of(&*shown, what)
                    });
                    continue;
                };
                // Without sets for each game mode the one of survival is that of all.
                let is_main = mode.is_none() && own == Mode(0);
                if mode.is_none() && !is_main && !self.has_modes {
                    continue;
                }
                let whose = Whose {
                    owner: shelf.owner,
                    mode: (!is_main).then_some(own),
                };
                let mut say = |key: &str, what| {
                    lost.push(Problem {
                        key: format!("{name}.{key}"),
                        ..Problem::of(&*shown, what)
                    });
                };
                let set = profile::read(profile, shelf.shares, &places, &mut say);
                found.push((whose, set));
            }
            for (whose, set) in found {
                let mut say = |share: Share, slot: u8| {
                    let name = whose.mode.unwrap_or(Mode(0));
                    lost.push(Problem {
                        key: format!("{}.{}.{slot}", profile::word(name), share.name()),
                        ..Problem::of(&*shown, Message::new("moving.players.unknown-item"))
                    });
                };
                brought.add(whose, set, goods, &mut say);
            }
        }
        brought
    }

    /// What a set is called for an operator.
    pub fn name(&self, owner: Owner) -> &str {
        let shelf = self.all.iter().find(|shelf| shelf.owner == owner);
        let shown = shelf.map_or("", |shelf| &shelf.shown);
        shown.rsplit_once('/').map_or(shown, |(_, name)| name)
    }
}

/// So many files without a player are named for each world and group.
const MOST_NAMED: usize = 100;

/// Reads a file; `None` if there is none.
fn json(path: &Path) -> Result<Option<Value>, Message> {
    let failed = |error: std::io::Error| {
        Message::new("moving.players.not-read").arg(Message::text(error.to_string()))
    };
    let bytes = match fs::metadata(path).and_then(|file| {
        if file.len() > LARGEST {
            return Err(ErrorKind::FileTooLarge.into());
        }
        fs::read(path)
    }) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(error)),
    };
    let read = serde_json::from_slice(&bytes);
    read.map(Some)
        .map_err(|_| Message::new("moving.players.damaged"))
}
