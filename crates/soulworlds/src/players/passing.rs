//! Items on their way from one player to another. At every moment they are in what is saved of one of the
//! two, see `core::carried::order`. Whoever is in the game is saved with everybody else there in one go;
//! for somebody who is away each step waits until the one before is on the disk.
//!
//! `inventories/on-the-way.txt` names those who may owe something, so that it goes on after a crash.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;

use soulkit::files;
use soulkit_server::sdk::nbt::Compound;
use soulkit_server::sdk::{OfflinePlayer, Owner, Player, Uuid, scheduler};
use soulkit_server::trouble;
use soulworlds_core::carried::{Order, Owed, Record, Told};

use super::reach::{Ask, Failed, Reply};
use super::{Players, data, lock};

const FILE: &str = "inventories/on-the-way.txt";
/// So many can be on their way at a time.
const AT_MOST: usize = 500;
/// How many ticks lie between two looks at those that wait.
const PAUSE: u64 = 20;

/// Those on their way.
#[derive(Debug)]
pub struct Passing {
    file: PathBuf,
    all: Mutex<All>,
    /// Who is in the file. Held while it is written, so never in a tick.
    noted: Mutex<BTreeSet<u128>>,
}

#[derive(Debug, Default)]
struct All {
    items: Vec<Item>,
    /// Whether somebody looks after them.
    is_watched: bool,
}

#[derive(Clone, Debug)]
struct Item {
    from: u128,
    owed: Owed,
    step: Step,
    /// Whether somebody is at it.
    is_busy: bool,
}

/// How far it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// It is owed, and that may have to be on the disk.
    Out,
    /// It has come, and that has to be on the disk.
    In,
}

impl Passing {
    pub fn new(folder: &std::path::Path) -> Self {
        Self {
            file: folder.join(FILE),
            all: Mutex::default(),
            noted: Mutex::default(),
        }
    }

    /// Whether there is room for one more.
    pub fn has_room(&self) -> bool {
        lock(&self.all).items.len() < AT_MOST
    }

    /// Notes somebody who is about to owe something. When this returns, it is on the disk. Touches files.
    pub fn note(&self, from: u128) -> io::Result<()> {
        let mut noted = lock(&self.noted);
        if noted.insert(from)
            && let Err(why) = self.write(&noted)
        {
            noted.remove(&from);
            return Err(why);
        }
        Ok(())
    }

    fn write(&self, noted: &BTreeSet<u128>) -> io::Result<()> {
        let lines = noted.iter().map(|player| format!("{player:032x}"));
        let mut lines = lines.collect::<Vec<_>>().join(
            "
",
        );
        lines.push('\n');
        files::write(&self.file, lines.as_bytes())
    }
}

/// The record of a player that is on the disk, if the newest one is.
pub fn on_disk(player: u128) -> Option<Record> {
    let who = OfflinePlayer::of(Uuid::from_u128(player));
    let data = who.saved_data().ok().flatten()?;
    let record = data::saved_record(&Compound::from_bytes(&data).ok()?);
    who.data_on_disk().unwrap_or(false).then_some(record)
}

fn is_here(player: u128) -> bool {
    Player::new(Uuid::from_u128(player)).position().is_ok()
}

impl Players {
    /// After the start: whatever was on its way goes on. Beside the game.
    pub fn go_on(&self) {
        let text = fs::read_to_string(&self.0.passing.file).unwrap_or_default();
        let players = text.lines().map(|line| u128::from_str_radix(line, 16));
        let players: Vec<_> = players.filter_map(Result::ok).collect();
        lock(&self.0.passing.noted).extend(&players);
        for player in players {
            self.look_at_owed(player);
        }
    }

    /// Whatever somebody owes goes to whom it belongs.
    pub fn look_at_owed(&self, from: u128) {
        self.reach(from, Ask::Owed, move |me, reply| {
            if let Ok(Reply::Owed(all)) = reply {
                if all.is_empty() {
                    return me.has_nothing(from);
                }
                for owed in all {
                    me.pass(from, owed);
                }
            }
        });
    }

    /// Brings items to whom they belong. They are owed already.
    pub fn pass(&self, from: u128, owed: Owed) {
        let mut all = lock(&self.0.passing.all);
        if all.items.iter().any(|own| own.owed.number == owed.number) {
            return;
        }
        // Between two who are here nothing has to wait.
        let is_quick = is_here(from) && is_here(owed.to);
        let number = owed.number;
        all.items.push(Item {
            from,
            owed,
            step: Step::Out,
            is_busy: is_quick,
        });
        drop(all);
        if is_quick {
            self.bring(number);
        }
        self.watch();
    }

    fn watch(&self) {
        let mut all = lock(&self.0.passing.all);
        if all.is_watched || all.items.is_empty() {
            return;
        }
        all.is_watched = true;
        drop(all);
        let me = self.clone();
        let asked = scheduler::run_on(Owner::Background, PAUSE, move |_| {
            me.look_at_all();
            lock(&me.0.passing.all).is_watched = false;
            me.watch();
            Ok(())
        });
        if let Err(why) = asked {
            // They go on after the next start.
            trouble::note("items on their way", &why);
        }
    }

    /// Takes the next step with each that is ready.
    fn look_at_all(&self) {
        let waiting = lock(&self.0.passing.all).items.clone();
        let mut saved: HashMap<u128, Option<Record>> = HashMap::new();
        let mut is_saved = |player, is_so: &dyn Fn(&Record) -> bool| {
            let own = saved.entry(player).or_insert_with(|| on_disk(player));
            own.as_ref().is_some_and(is_so)
        };
        for item in waiting.into_iter().filter(|item| !item.is_busy) {
            let number = item.owed.number;
            let is_owed = |record: &Record| record.owed().iter().any(|own| own.number == number);
            let is_ready = match item.step {
                Step::Out => {
                    is_here(item.from) && is_here(item.owed.to) || is_saved(item.from, &is_owed)
                }
                Step::In => is_saved(item.owed.to, &|record| record.has_got(number)),
            };
            if is_ready && self.takes(number) {
                match item.step {
                    Step::Out => self.bring(number),
                    Step::In => self.settle(item.from, number),
                }
            }
        }
    }

    /// Whether nobody else is at it, who then is this one.
    fn takes(&self, number: u64) -> bool {
        let mut all = lock(&self.0.passing.all);
        let mut own = all.items.iter_mut();
        let own = own.find(|own| own.owed.number == number && !own.is_busy);
        own.map(|own| own.is_busy = true).is_some()
    }

    fn put_down(&self, number: u64, step: Option<Step>) {
        let mut all = lock(&self.0.passing.all);
        for own in all.items.iter_mut().filter(|own| own.owed.number == number) {
            own.is_busy = false;
            own.step = step.unwrap_or(own.step);
        }
    }

    fn bring(&self, number: u64) {
        let all = lock(&self.0.passing.all);
        let own = all.items.iter().find(|own| own.owed.number == number);
        let Some(owed) = own.map(|own| own.owed.clone()) else {
            return;
        };
        drop(all);
        let (to, order) = (owed.to, Order::Receive(owed));
        self.reach(to, Ask::Do(order), move |me, reply| {
            let has_come = matches!(reply, Ok(Reply::Told(Told::Done)));
            if let Err(Failed::Refused(why)) = &reply {
                me.tell_failed(Uuid::from_u128(to), why);
            }
            me.put_down(number, has_come.then_some(Step::In));
            if has_come {
                me.show_again(to, Some(number));
            }
        });
    }

    fn settle(&self, from: u128, number: u64) {
        self.reach(from, Ask::Do(Order::Settle(number)), move |me, reply| {
            if reply.is_err() {
                return me.put_down(number, None);
            }
            let mut all = lock(&me.0.passing.all);
            all.items.retain(|own| own.owed.number != number);
            let is_last = !all.items.iter().any(|own| own.from == from);
            drop(all);
            if is_last {
                me.look_at_owed(from);
            }
        });
    }

    /// Somebody owes nothing any more, and that is on the disk or comes there at some time: then a look
    /// at them after the next start is for nothing, but harmless.
    fn has_nothing(&self, from: u128) {
        let me = self.clone();
        let asked = scheduler::run_async(move || {
            let is_done = !lock(&me.0.passing.all)
                .items
                .iter()
                .any(|own| own.from == from);
            // Who is looked at may owe something in a moment.
            if !is_done || me.is_looked_at(from) {
                return;
            }
            let mut noted = lock(&me.0.passing.noted);
            if noted.remove(&from)
                && let Err(why) = me.0.passing.write(&noted)
            {
                noted.insert(from);
                trouble::note("items on their way", &why);
            }
        });
        if let Err(why) = asked {
            trouble::note("items on their way", &why);
        }
    }
}

/// Numbers for items. No two are the same, also after a restart.
pub fn number() -> u64 {
    static LAST: Mutex<u64> = Mutex::new(0);
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let micros = since.map_or(0, |since| u64::try_from(since.as_micros()).unwrap_or(0));
    let mut last = lock(&LAST);
    *last = micros.max(*last + 1);
    *last
}
