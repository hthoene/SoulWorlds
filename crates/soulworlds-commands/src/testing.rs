//! Worlds for tests of commands, with files of their own and players who are only made up.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::config::Current;
use soulkit::message::Message;
use soulkit::pos::BlockBox;
use soulkit::testing::{English, folder};
use soulworlds_core::belongings::Belongings;
use soulworlds_core::carried::changes::{Change, What, Who};
use soulworlds_core::destination::{Place, Read};
use soulworlds_core::group::{Owner, Shares};
use soulworlds_core::kept::{AllKept, Kept, Reason};
use soulworlds_core::name::{Key, new_world};
use soulworlds_core::outside::{Claim, Questions};
use soulworlds_core::portal::{Portal, Selected};
use soulworlds_core::rest::{Holder, HolderKind};
use soulworlds_core::rule::Purge;
use soulworlds_core::rule::border::Border;
use soulworlds_core::rule::game::GameRule;
use soulworlds_core::settings::Settings;
use soulworlds_core::store::{Files as _, Known, Written};
use soulworlds_core::view::{Status, View, WorldNumber};
use soulworlds_core::work::order::Order;
use soulworlds_core::work::{Operation, check};
use soulworlds_core::world::{Entry, Environment};

use crate::foreign::Through;
use crate::seen::{Asker, Registered};
use crate::{
    AtBorder, BeforeAndAfter, Counted, Edit, Gift, Inventories, Moving, Person, Portals, Seen,
    Server, Show, ShowUsage, Travel, Trip, Usage, Use, Weighed,
};

/// The seed that is drawn.
pub const SEED: i64 = 7;

/// What time it is.
pub const NOW: u64 = 1_000_000;

/// Worlds and who is in them.
#[derive(Clone, Debug)]
pub struct Town {
    known: Arc<Known<()>>,
    people: Arc<Mutex<Vec<Person>>>,
    asked: Arc<Mutex<Vec<String>>>,
    told: Arc<Mutex<Vec<Message>>>,
    border: Arc<Mutex<Border>>,
    rules: Arc<Mutex<BTreeMap<String, String>>>,
    selected: Arc<Mutex<Option<Selected>>>,
    chosen: Arc<Mutex<Option<String>>>,
    changes: Arc<Mutex<Vec<Arc<Change>>>>,
    questions: Arc<Mutex<Questions>>,
    /// The orders of the operations that were asked for.
    pub orders: Arc<Mutex<Vec<Arc<Order>>>>,
    /// When every world was last saved.
    pub saved: Arc<Mutex<Option<u64>>>,
    /// The folder of the plugin.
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
            told: Arc::default(),
            border: Arc::new(Mutex::new(Border {
                center: [0.0, 0.0],
                width: 1000.0,
                target: 1000.0,
                ticks: 0,
                damage: 0.2,
                buffer: 5.0,
                warning_blocks: 5,
                warning_seconds: 15,
            })),
            rules: Arc::default(),
            selected: Arc::default(),
            chosen: Arc::default(),
            changes: Arc::default(),
            questions: Arc::default(),
            orders: Arc::default(),
            saved: Arc::default(),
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
            portals: Arc::new(self.clone()),
            inventories: Arc::new(self.clone()),
            through: Through::default(),
            line: None,
        }
    }

    /// Changes a world as a command would.
    pub fn edit(&self, name: &str, edit: impl FnOnce(&mut Entry)) {
        let key = Key::parse(name).unwrap();
        assert!(self.known.change(|view| view.edit(&key, edit)).is_some());
    }

    /// Takes a world out of the list.
    pub fn forget(&self, name: &str) {
        let key = Key::parse(name).unwrap();
        assert!(self.known.change(|view| view.take(&key)).is_some());
    }

    /// What is known about a world.
    pub fn entry(&self, name: &str) -> Entry {
        let view = self.known.view();
        Entry::clone(&view.get(&Key::parse(name).unwrap()).unwrap().entry)
    }

    /// Says what a world is doing.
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

    /// Another plugin looks after the worlds with such names.
    pub fn claim(&self, plugin: &str, worlds: &str) {
        let claim = Claim {
            plugin: plugin.into(),
            worlds: worlds.into(),
            group: None,
        };
        self.known.change(|view| view.claims.set(plugin, [claim]));
    }

    /// Keeps a world with this number and name, deleted so many hours ago.
    pub fn keep(&self, number: u64, name: &str, hours: u64) {
        let (name, key) = new_world(name).unwrap();
        let entry = Entry::new(name, key, Environment::Normal);
        let kept = Kept {
            number,
            reason: Reason::Deleted,
            entry,
            belongings: Belongings::default(),
            since: NOW - hours * 3600,
            bytes: 1_500_000,
            was_loaded: true,
            has_own_folder: false,
            is_damaged: false,
        };
        self.known.change(|view| {
            let all = view.kept.all().iter().map(|kept| Kept::clone(kept));
            view.kept = AllKept::new(all.chain([kept]));
        });
    }

    /// The operations and journeys that were asked for since this was asked last. None of them is done.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    /// What came to the asker of a border.
    pub fn told(&self) -> Vec<String> {
        let told = std::mem::take(&mut *self.told.lock().unwrap());
        told.iter().map(|line| english().text(line)).collect()
    }

    /// As on a server where all worlds have the same game rules.
    pub fn share_values(&self) {
        self.known.change(|view| view.shares_values = true);
    }

    /// What has been set for a rule in a world.
    pub fn rule(&self, world: &str, rule: &str) -> Option<String> {
        let rules = self.rules.lock().unwrap();
        rules.get(&format!("{world} {rule}")).cloned()
    }

    /// The settings with their file.
    pub fn settings(&self) -> &Arc<Current<Settings>> {
        self.known.settings()
    }

    /// Settings that were changed there count now.
    pub fn use_settings(&self) {
        self.known.use_settings();
    }

    /// Writes the worlds and what belongs to them.
    pub fn save(&self) {
        self.known.save().unwrap();
    }

    /// The worlds as their file has them.
    pub fn written(&self) -> Written {
        self.known.written()
    }

    /// Sets a setting as the command does.
    pub fn configure(&self, key: &str, value: &str) {
        self.known.configure(key, value).unwrap();
    }

    /// Selects a box, for everybody.
    pub fn select(&self, world: Key, area: BlockBox) {
        *self.selected.lock().unwrap() = Some((world, area));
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
    fn game_rules(&self) -> Arc<[GameRule]> {
        let rule = |name: &str, default: &str, range| GameRule {
            name: name.into(),
            default: default.into(),
            range,
        };
        Arc::new([
            rule("keep_inventory", "false", None),
            rule("raids", "true", None),
            rule("random_tick_speed", "3", Some((0, 1000))),
        ])
    }

    fn generators(&self) -> Vec<Registered> {
        let one = |name: &str, plugin: &str| Registered {
            name: name.to_owned(),
            plugin: plugin.to_owned(),
        };
        vec![
            one("plugin:sky", "skylands"),
            one("plugin:sky:islands", "skylands"),
            one("plugin:bukkit", "openbukkit"),
            one("bukkit:Terra", "openbukkit"),
        ]
    }

    fn last_save(&self, _: &Key) -> Result<Option<u64>, Message> {
        Ok(*self.saved.lock().unwrap())
    }

    fn game_rule(&self, world: &Key, rule: &GameRule) -> Option<String> {
        let set = self.rule(world.short(), &rule.name);
        set.or_else(|| Some(rule.default.to_string()))
    }

    fn set_game_rule(&self, world: &Key, rule: &GameRule, value: &str) -> Result<(), Message> {
        let mut rules = self.rules.lock().unwrap();
        rules.insert(format!("{} {}", world.short(), rule.name), value.to_owned());
        Ok(())
    }

    fn border(&self, _: &Key, look: AtBorder, _: Asker) -> Result<(), Message> {
        let mut border = self.border.lock().unwrap();
        let answer = look(*border).map_or_else(
            |why| vec![why],
            |(new, answer)| {
                *border = new.unwrap_or(*border);
                answer
            },
        );
        self.told.lock().unwrap().extend(answer);
        Ok(())
    }

    fn purge(&self, world: &Key, purge: Purge, _: Asker) -> Result<(), Message> {
        let asked = format!("{} {purge:?}", world.short());
        self.asked.lock().unwrap().push(asked);
        Ok(())
    }

    fn change(&self, _: Sender, edit: &mut dyn FnMut(&mut View)) {
        self.known.change(|view| edit(view));
    }

    fn open_question(&self) -> Option<u64> {
        Some(self.questions.lock().unwrap().open())
    }

    /// Whoever refuses here is always the arena.
    fn close_question(&self, number: u64) -> Message {
        let mut questions = self.questions.lock().unwrap();
        assert!(questions.explain(number, "arena", "A match is on."));
        questions.close(number)
    }

    fn work(
        &self,
        operation: Box<dyn Operation>,
        _: Asker,
        order: Option<Arc<Order>>,
    ) -> Result<(), Message> {
        check(&*operation, &self.known.view())?;
        self.orders.lock().unwrap().extend(order);
        self.asked.lock().unwrap().push(format!("{operation:?}"));
        Ok(())
    }

    fn weigh(&self, _: &Key) -> Weighed {
        Weighed {
            bytes: Counted {
                number: 12_000_000,
                is_all: true,
            },
            players: Counted {
                number: 3,
                is_all: false,
            },
        }
    }

    fn usage(&self, show: ShowUsage, _: Asker) {
        let view = self.known.view();
        let open = view.worlds().iter().filter(|world| world.is_open());
        let worlds = (1..).zip(open).map(|(number, world)| Use {
            world: world.entry.key.clone(),
            players: number,
            chunks: number * 100,
            beings: number * 10,
            bytes: Counted {
                number: 12_000_000,
                is_all: number != 1,
            },
            tick: 1.26,
            holders: (number == 1)
                .then(|| Holder {
                    kind: HolderKind::Plugin("shop".into()),
                    chunks: 3,
                })
                .into_iter()
                .collect(),
        });
        let answer = show(Usage {
            worlds: worlds.collect(),
            longest: Some((Duration::from_micros(1_340), "admin.usage.purge")),
        });
        self.told.lock().unwrap().extend(answer);
    }

    fn now(&self) -> u64 {
        NOW
    }

    fn draw_seed(&self) -> i64 {
        SEED
    }

    fn people(&self, _: Sender) -> Vec<Person> {
        self.people.lock().unwrap().clone()
    }

    fn take_over(&self, what: Moving, _: Asker) -> Result<Vec<Message>, Message> {
        self.asked.lock().unwrap().push(format!("{what:?}"));
        Ok(Vec::new())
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

    fn go(&self, trip: Trip, _: Asker) {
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

    fn set_spawn(&self, place: Place, _: Asker) {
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

impl Portals for Town {
    fn selected(&self, _: u128) -> Result<Selected, Message> {
        let selected = self.selected.lock().unwrap().clone();
        selected.ok_or_else(|| Message::new("portal.nothing-selected"))
    }

    fn give_wand(&self, player: u128) -> Result<Message, Message> {
        self.asked.lock().unwrap().push(format!("wand {player}"));
        Ok(Message::new("portal.wand.given"))
    }

    fn chosen(&self, _: u128) -> Option<String> {
        self.chosen.lock().unwrap().clone()
    }

    fn choose(&self, _: u128, portal: &Portal) {
        *self.chosen.lock().unwrap() = Some(portal.name.to_string());
    }

    fn debug(&self, _: u128, wanted: Option<bool>) -> bool {
        wanted.unwrap_or(true)
    }

    fn clear(&self, portal: &Portal) {
        self.asked
            .lock()
            .unwrap()
            .push(format!("clear {}", portal.name));
    }
}

impl Inventories for Town {
    fn show(&self, viewer: u128, show: Show) {
        let asked = format!(
            "show {viewer} {} {} {} {:?} chest {} change {}",
            show.player,
            show.place,
            owners(&show.of),
            show.mode.map(|mode| mode.0),
            show.is_ender_chest,
            show.can_change,
        );
        self.asked.lock().unwrap().push(asked);
    }

    fn give(&self, gift: Gift, _: Asker) -> Result<(), Message> {
        if gift.item == "moon" {
            return Err(Message::text("No such item."));
        }
        let asked = format!(
            "give {} {} {:?} {} {}",
            gift.player,
            gift.place,
            gift.mode.map(|mode| mode.0),
            gift.item,
            gift.amount,
        );
        self.asked.lock().unwrap().push(asked);
        Ok(())
    }

    fn change_all(&self, who: Who, edit: Edit, _: Asker) -> Result<(), Message> {
        let asked = format!("{who:?} {edit:?}");
        self.asked.lock().unwrap().push(asked);
        let what = match edit {
            Edit::Change(what) => what,
            Edit::Copy { .. } => return Ok(()),
        };
        let mut changes = self.changes.lock().unwrap();
        let number = changes.len() as u64 + 1;
        if let What::Undo(undone) = what {
            changes.retain(|own| own.number != undone);
            return Ok(());
        }
        changes.push(Arc::new(Change {
            number,
            made: NOW - 120,
            who,
            what,
            is_done: false,
            is_fixed: false,
        }));
        Ok(())
    }

    fn last_change(&self) -> Option<Arc<Change>> {
        self.changes.lock().unwrap().last().cloned()
    }

    fn count(&self) -> usize {
        12
    }

    fn change_groups(
        &self,
        _: Sender,
        edit: &dyn Fn(&mut View) -> Result<(), Message>,
    ) -> Result<BeforeAndAfter, Message> {
        let before = self.known.view();
        let mut after = View::clone(&before);
        edit(&mut after)?;
        self.known.change(|view| edit(view))?;
        Ok((before, self.known.view()))
    }
}

fn owners(of: &[(Owner, Shares)]) -> String {
    let names = of.iter().map(|(owner, shares)| {
        let kind = match owner {
            Owner::World(identity) => format!("world-{}", identity.0),
            Owner::Group(_) => "group".to_owned(),
        };
        format!("{kind}:{}", shares.names().join("+"))
    });
    names.collect::<Vec<_>>().join(" ")
}

/// What commands see of a new folder, which is there as well.
pub fn seen(name: &str) -> (Seen, PathBuf) {
    let town = Town::new(name, &[]);
    (town.seen(), town.folder)
}

/// All texts.
pub fn english() -> English {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang");
    English::read("soulworlds", folder)
}
