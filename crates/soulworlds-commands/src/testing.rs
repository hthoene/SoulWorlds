//! Worlds for tests of commands, with files of their own and players who are only made up.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit::testing::{English, folder};
use soulworlds_core::destination::{Place, Read};
use soulworlds_core::name::{Key, new_world};
use soulworlds_core::store::{Files as _, Known};
use soulworlds_core::view::{Status, View, WorldNumber};
use soulworlds_core::work::{Operation, check};
use soulworlds_core::world::{Entry, Environment};

use crate::{Person, Seen, Server, Travel, Trip};

/// The seed that is drawn.
pub const SEED: i64 = 7;

/// Worlds and who is in them.
#[derive(Clone, Debug)]
pub struct Town {
    known: Arc<Known<()>>,
    people: Arc<Mutex<Vec<Person>>>,
    asked: Arc<Mutex<Vec<String>>>,
    pub folder: PathBuf,
}

impl Town {
    /// Unloaded worlds with these names. `folder` is the test's own.
    pub fn new(name: &str, worlds: &[&str]) -> Self {
        let folder = folder(name);
        let (known, problems) = Known::open(folder.clone(), ());
        assert_eq!(problems, []);
        let entries = worlds.iter().map(|name| {
            let environment = if name.ends_with("_nether") {
                Environment::Nether
            } else {
                Environment::Normal
            };
            let (name, key) = new_world(name).unwrap();
            Entry::new(name, key, environment)
        });
        known.change(|view| view.put_all(entries));
        Self {
            known: Arc::new(known),
            people: Arc::default(),
            asked: Arc::default(),
            folder,
        }
    }

    /// What commands see from now on. They do not follow changes, as on a server within one line.
    pub fn seen(&self) -> Seen {
        Seen {
            view: self.known.view(),
            files: Arc::clone(&self.known) as _,
            server: Arc::new(self.clone()),
            travel: Arc::new(self.clone()),
        }
    }

    pub fn edit(&self, name: &str, edit: impl FnOnce(&mut Entry)) {
        let key = Key::parse(name).unwrap();
        assert!(self.known.change(|view| view.edit(&key, edit)).is_some());
    }

    pub fn entry(&self, name: &str) -> Entry {
        let view = self.known.view();
        Entry::clone(&view.get(&Key::parse(name).unwrap()).unwrap().entry)
    }

    pub fn set(&self, name: &str, status: Status) {
        let key = Key::parse(name).unwrap();
        assert!(self.known.change(|view| view.set_status(&key, status)));
    }

    /// Loads a world under this number.
    pub fn open(&self, name: &str, index: u32) {
        let number = WorldNumber {
            index,
            generation: 1,
        };
        self.set(name, Status::Open(number));
    }

    /// As if the file of the worlds could not be read.
    pub fn close(&self) {
        self.known.change(|view| view.is_closed = true);
    }

    /// The operations and journeys that were asked for since this was asked last. None of them is done.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    pub fn configure(&self, key: &str, value: &str) {
        self.known.configure(key, value).unwrap();
    }

    /// Lets a player come into a world.
    pub fn enter(&self, name: &str, world: &str) {
        self.people.lock().unwrap().push(Person {
            name: name.to_owned(),
            world: Key::parse(world).unwrap(),
        });
    }
}

impl Server for Town {
    fn change(&self, edit: &mut dyn FnMut(&mut View)) {
        self.known.change(|view| edit(view));
    }

    fn work(&self, operation: Box<dyn Operation>, _: Sender) -> Result<(), Message> {
        check(&*operation, &self.known.view())?;
        self.asked.lock().unwrap().push(format!("{operation:?}"));
        Ok(())
    }

    fn draw_seed(&self) -> i64 {
        SEED
    }

    fn people(&self, _: Sender) -> Vec<Person> {
        self.people.lock().unwrap().clone()
    }

    fn awake(&self) -> Vec<String> {
        vec!["Hunger".to_owned()]
    }
}

impl Travel for Town {
    /// Anna, player 1, is where [`soulkit::testing::Somebody`] says, everybody else at 0.
    fn here(&self, player: u128) -> Option<Place> {
        let (world, at) = match player {
            1 => (Key::parse("overworld")?, [10.5, 64.0, -4.5]),
            _ => (self.people.lock().unwrap().first()?.world.clone(), [0.0; 3]),
        };
        Some(Place {
            world,
            at,
            pitch: 0.0,
            yaw: 0.0,
        })
    }

    fn go(&self, trip: Trip, _: Sender) {
        let view = self.known.view();
        let how = if trip.is_unsafe { " unsafe" } else { "" };
        let who = trip.who.iter().map(|(player, to)| {
            let (kind, name) = (to.kind(), to.name(&view));
            format!("{} {kind} {name}{how}", player.name)
        });
        let who = who.collect::<Vec<_>>().join(", ");
        self.asked.lock().unwrap().push(who);
    }

    fn check(&self, player: u128, to: Read) {
        let asked = format!("check {player} {}", to.kind());
        self.asked.lock().unwrap().push(asked);
    }

    fn set_spawn(&self, place: Place, _: Sender) {
        let Place {
            world,
            at,
            pitch,
            yaw,
        } = place;
        let asked = format!("spawn {} {at:?} {pitch} {yaw}", world.short());
        self.asked.lock().unwrap().push(asked);
    }
}

/// What commands see of a new folder, which is there as well.
pub fn seen(name: &str) -> (Seen, PathBuf) {
    let town = Town::new(name, &[]);
    (town.seen(), town.folder)
}

pub fn english() -> English {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang");
    English::read("soulworlds", folder)
}
