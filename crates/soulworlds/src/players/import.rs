//! Players who come from elsewhere: each one's sets go into the record, beside the tick and one by one.
//!
//! ```mermaid
//! flowchart LR
//!     next["next player"] --> off["not here: saved data"] --> disk["on the disk?"] --> over
//!     next --> on["in the game: on their owner"] --> disk
//!     next --> joins["about to join"] --> login["the login does it itself"] --> disk
//! ```
//!
//! What is lost with a player stands in the report before the player is changed, and the record says that
//! the import was there. So nothing is doubled when all begins anew after a crash.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulkit_server::sdk::{
    Ctx, ErrorCode, OfflinePlayer, Owner as On, Player, Result, Uuid, scheduler,
};
use soulkit_server::trouble;
use soulworlds_commands::Asker;
use soulworlds_core::carried::{Bringing, Brought, Came, Goods, Import, Record};
use soulworlds_core::group::{Mode, Owner};
use soulworlds_core::import::players::{Person, Shelves};
use soulworlds_core::named::Named as _;
use soulworlds_core::view::View;

use super::data::{self, Saved};
use super::data_files::DataFiles;
use super::reach::Failed;
use super::stock::{Seen, Stock};
use super::{Players, lock, now};
use crate::moving::{REPORT, Report};

/// So long it works at a time before others may.
const SLICE: Duration = Duration::from_millis(100);
/// Ticks until it looks again for somebody who was about to join, or whose data are not on the disk.
const AGAIN: u64 = 40;
/// So many players are told of with their items.
const SHOWN: usize = 5;

/// Where the sets come from.
#[derive(Debug)]
pub enum Source {
    /// The files of the original.
    Old(Shelves),
    /// Those of a server.
    Data(DataFiles),
}

/// An import of players.
#[derive(Debug)]
pub struct Pass {
    source: Source,
    import: Import,
    /// By UUID.
    people: Vec<Person>,
    /// The worlds as they would be; `None` if it is not only shown.
    shown: Option<Arc<View>>,
    report: Report,
    asker: Asker,
    tally: Mutex<Tally>,
    /// Those whose losses stand in the report: somebody can be read by the login and once more here.
    told: Mutex<HashSet<u128>>,
    /// Those in the game for whom there was nothing to do.
    without: Mutex<HashSet<u128>>,
}

/// What has become of them until now.
#[derive(Debug, Default)]
struct Tally {
    came: usize,
    already: usize,
    played: usize,
    without_data: usize,
    failed: usize,
    items: u64,
    /// The first ones, with their sets.
    first: Vec<Message>,
}

/// What is left to do.
#[derive(Debug, Default)]
struct Left {
    /// The next one of all.
    next: usize,
    /// Those who are looked at first: whoever is in the game, and whom the login has at the moment.
    later: Vec<usize>,
    /// Whoever was in the game at the beginning, so that nobody has two turns.
    first: Vec<usize>,
    /// Those whose data may not be on the disk.
    written: Vec<u128>,
    /// Whether everybody had their turn and it was only waited since then.
    has_waited: bool,
    /// Whether the asker knows how it has ended.
    is_told: bool,
    /// The items that are known.
    seen: Seen,
}

/// What became of one player.
enum Done {
    /// It is over with them.
    Yes,
    /// Their data have changed and have to come to the disk.
    Written,
    /// Somebody else has them at the moment.
    Later,
}

impl Pass {
    /// Finds out whom it is about. Touches files.
    pub fn new(
        source: Source,
        import: Import,
        shown: Option<Arc<View>>,
        report: Report,
        asker: Asker,
        lost: &mut Vec<Problem>,
    ) -> Self {
        let people = match &source {
            Source::Old(shelves) => shelves.people(lost),
            Source::Data(files) => files.people(),
        };
        Self {
            source,
            import,
            people,
            shown,
            report,
            asker,
            tally: Mutex::default(),
            told: Mutex::default(),
            without: Mutex::default(),
        }
    }

    /// Where everything about it stands.
    pub const fn report(&self) -> &Report {
        &self.report
    }

    fn person(&self, id: u128) -> Option<&Person> {
        self.at(id).map(|at| &self.people[at])
    }

    fn at(&self, id: u128) -> Option<usize> {
        self.people
            .binary_search_by_key(&id, |person| person.id)
            .ok()
    }

    /// Reads the sets of somebody and writes into the report what is lost of them.
    fn read(
        &self,
        person: &Person,
        saved: &Compound,
        view: &View,
        goods: &mut dyn Goods,
    ) -> Brought {
        let set = &view.settings.inventories.share_handling;
        let has_modes = set.enable_gamemode_share_handling;
        let mode = saved.get("playerGameType").and_then(Nbt::as_i64);
        let mode = Mode(mode.and_then(|mode| u8::try_from(mode).ok()).unwrap_or(0));
        let world = data::saved_world(saved);
        let mut lost = Vec::new();
        let brought = match &self.source {
            Source::Old(shelves) => {
                let here = (world.as_ref(), has_modes.then_some(mode));
                shelves.read(person, here, view, goods, &mut lost)
            }
            Source::Data(files) => files.read(person.id, has_modes, goods, &mut lost),
        };
        if lock(&self.told).insert(person.id) {
            let lines: Vec<_> = lost.iter().map(Problem::message).collect();
            self.report.add(&lines);
        }
        brought
    }

    /// Counts what became of somebody and writes down what did not come.
    fn note(&self, person: &Person, brought: &Bringing, view: &View) {
        let name = || Message::text(&*person.name);
        let set_name = |owner| match owner {
            Owner::Group(number) => {
                let mut all = view.groups().all().iter();
                let own = all.find(|group| group.number == number);
                own.map_or_else(|| number.to_string(), |group| group.name().to_owned())
            }
            Owner::World(identity) => {
                let mut all = view.worlds().iter();
                let own = all.find(|world| world.entry.identity == Some(identity));
                own.map_or_else(
                    || identity.to_string(),
                    |world| world.entry.name.to_string(),
                )
            }
        };
        let mut lines = Vec::new();
        for set in &brought.sets {
            // A fresh one is worn as the server has saved it, which everybody expects.
            let is_usual = set.is_live && brought.is_fresh;
            if set.after < set.before && !is_usual {
                let text = if set.is_live {
                    "moving.players.in-use"
                } else {
                    "moving.players.kept"
                };
                let line = Message::new(text).arg(name());
                let line = line.arg(Message::text(set_name(set.whose.owner)));
                lines.push(line.arg(set.before - set.after));
            }
        }
        let mut tally = lock(&self.tally);
        match brought.came {
            Came::Yes => {
                tally.came += 1;
                tally.items += brought.sets.iter().map(|set| set.after).sum::<u64>();
                if tally.first.len() < SHOWN {
                    let sets = brought.sets.iter().map(|set| {
                        let text = if set.is_live {
                            "moving.players.set-in-use"
                        } else {
                            "moving.players.set"
                        };
                        let set_name = Message::text(set_name(set.whose.owner));
                        Message::new(text)
                            .arg(set_name)
                            .arg(set.before)
                            .arg(set.after)
                    });
                    let mut parts = Vec::new();
                    for set in sets {
                        if !parts.is_empty() {
                            parts.push(Message::text(", "));
                        }
                        parts.push(set);
                    }
                    let line = Message::new("moving.players.shown").arg(name());
                    tally.first.push(line.arg(Message::join(parts)));
                }
            }
            Came::Already => tally.already += 1,
            Came::Played => {
                tally.played += 1;
                lines.push(Message::new("moving.players.played").arg(name()));
            }
            Came::Nothing => {}
        }
        drop(tally);
        self.report.add(&lines);
    }

    /// Somebody could not be taken over, for this reason.
    fn fail(&self, person: &Person, why: &'static str) {
        let line = Message::new(why).arg(Message::text(&*person.name));
        self.report.add(&[line]);
    }

    /// Says how it has ended.
    fn end(&self, players: &Players) {
        let tally = lock(&self.tally);
        let mut lines = vec![
            Message::new("moving.players.over")
                .arg(tally.came)
                .arg(tally.items),
        ];
        for (text, count) in [
            ("moving.players.count-already", tally.already),
            ("moving.players.count-played", tally.played),
            ("moving.players.count-without-data", tally.without_data),
            ("moving.players.count-failed", tally.failed),
        ] {
            if count > 0 {
                lines.push(Message::new(text).arg(count));
            }
        }
        lines.extend(tally.first.iter().cloned());
        drop(tally);
        self.report.add(&lines);
        if self.shown.is_some() {
            lines.push(Message::new("moving.migrate.only-shown"));
        }
        lines.push(
            Message::new("moving.migrate.report")
                .arg(REPORT)
                .tone(Tone::Quiet),
        );
        // Whoever has asked may be gone, and somebody has to know.
        let asker = match self.asker.sender {
            Sender::Player(id) if Player::new(Uuid::from_u128(id)).position().is_err() => {
                Sender::Console.into()
            }
            _ => self.asker.clone(),
        };
        for line in lines {
            players.0.worlds.tell(&asker, line);
        }
    }
}

impl Players {
    /// Takes over players, or only counts them. `then` runs once all of them are on the disk; if the
    /// server stops before, it never does. From now on logins do it for whoever comes.
    pub fn import(&self, pass: Arc<Pass>, then: impl FnOnce() + Send + 'static) {
        if pass.shown.is_none() {
            *lock(&self.0.importing) = Some(Arc::clone(&pass));
        }
        // Whoever is in the game needs it at once.
        let here = Player::online().unwrap_or_default();
        let here = here.iter().map(|player| player.uuid().to_u128());
        let here = here.filter_map(|id| pass.at(id));
        let first: Vec<_> = here.collect();
        let left = Left {
            later: first.clone(),
            first,
            ..Left::default()
        };
        self.next_slice(pass, left, 0, Box::new(then));
    }

    fn next_slice(&self, pass: Arc<Pass>, left: Left, ticks: u64, then: Box<dyn FnOnce() + Send>) {
        let me = self.clone();
        let asked = scheduler::run_on(On::Background, ticks, move |_| {
            me.slice(pass, left, then);
            Ok(())
        });
        // The server is stopping. The next start goes on.
        if let Err(why) = asked {
            trouble::note("taking over players", &why);
        }
    }

    /// Works for a moment.
    fn slice(&self, pass: Arc<Pass>, mut left: Left, then: Box<dyn FnOnce() + Send>) {
        let began = Instant::now();
        let view = pass.shown.clone().unwrap_or_else(|| self.view());
        let goods = match self.goods() {
            Ok(goods) => goods,
            Err(why) => return trouble::note("the items of the server", &why),
        };
        let mut seen = std::mem::take(&mut left.seen);
        let mut goods = Stock::new(goods, &mut seen);
        for at in std::mem::take(&mut left.later) {
            self.one(&pass, at, &view, &mut goods, &mut left);
        }
        while left.next < pass.people.len() && began.elapsed() < SLICE {
            let at = left.next;
            left.next += 1;
            if !left.first.contains(&at) {
                self.one(&pass, at, &view, &mut goods, &mut left);
            }
        }
        left.seen = seen;
        if left.next < pass.people.len() {
            return self.next_slice(pass, left, 0, then);
        }
        let import = pass.import;
        left.written.retain(|id| !lock(&pass.without).contains(id));
        let mut again = Vec::new();
        left.written.retain(|id| match standing(*id, import) {
            Standing::Safe => false,
            Standing::OnItsWay => true,
            Standing::Missing => {
                again.push(*id);
                false
            }
        });
        for id in again {
            left.later.extend(pass.at(id));
        }
        let is_over = left.later.is_empty() && left.written.is_empty();
        // Whoever is in the game is saved only some minutes later.
        if is_over || left.later.is_empty() && left.has_waited && !left.is_told {
            if !left.is_told {
                pass.end(self);
            }
            left.is_told = true;
        }
        if is_over {
            *lock(&self.0.importing) = None;
            then();
        } else {
            left.has_waited = left.later.is_empty();
            self.next_slice(pass, left, AGAIN, then);
        }
    }

    fn one(
        &self,
        pass: &Arc<Pass>,
        at: usize,
        view: &View,
        goods: &mut Stock<'_>,
        left: &mut Left,
    ) {
        let person = &pass.people[at];
        match self.take_over(pass, person, view, goods) {
            Ok(Done::Yes) => {}
            Ok(Done::Written) => left.written.push(person.id),
            Ok(Done::Later) => left.later.push(at),
            Err(why) => {
                let line = Message::new("moving.players.failed").arg(Message::text(&*person.name));
                pass.report.add(&[line.arg(Message::text(why.to_string()))]);
                lock(&pass.tally).failed += 1;
            }
        }
    }

    fn take_over(
        &self,
        pass: &Arc<Pass>,
        person: &Person,
        view: &View,
        goods: &mut Stock<'_>,
    ) -> Result<Done> {
        let one = OfflinePlayer::of(Uuid::from_u128(person.id));
        let is_shown = pass.shown.is_some();
        // Whoever changes it at the same time would lose one of the two.
        let held = (!is_shown).then(|| self.0.gate.hold(person.id));
        if matches!(held, Some(None)) {
            return Ok(Done::Later);
        }
        let Some(bytes) = one.saved_data()? else {
            // Somebody who is here for the first time has none until they leave.
            pass.fail(person, "moving.players.no-data");
            lock(&pass.tally).without_data += 1;
            return Ok(Done::Yes);
        };
        let saved = Compound::from_bytes(&bytes)?;
        let mut record = match data::read_saved(&saved) {
            Saved::Record(record) => record,
            Saved::Damaged => {
                pass.fail(person, "moving.players.damaged-record");
                lock(&pass.tally).failed += 1;
                return Ok(Done::Yes);
            }
        };
        if record.has_import(pass.import) {
            lock(&pass.tally).already += 1;
            // One that was written a moment ago can still be on its way.
            return Ok(Done::Written);
        }
        if !is_shown && Player::new(one.uuid).position().is_ok() {
            let brought = pass.read(person, &saved, view, goods);
            self.take_over_here(pass, one.uuid, brought)?;
            return Ok(Done::Written);
        }
        // What was noted before means what they had before.
        if !is_shown && record.done() < self.0.newest() {
            return match self.catch_up_away(one.uuid) {
                Ok(_) => Ok(Done::Later),
                Err(why) => {
                    let why = match why {
                        Failed::Refused(why) => why,
                        why => format!("{why:?}"),
                    };
                    let line =
                        Message::new("moving.players.failed").arg(Message::text(&*person.name));
                    pass.report.add(&[line.arg(Message::text(why))]);
                    lock(&pass.tally).failed += 1;
                    Ok(Done::Yes)
                }
            };
        }
        let brought = pass.read(person, &saved, view, goods);
        let done = record.bring(&brought, pass.import, &now(view));
        if is_shown || done.came != Came::Yes {
            pass.note(person, &done, view);
            return Ok(Done::Yes);
        }
        let new = Compound::new().with(data::VALUES, data::with_record(&saved, &record));
        match one.save_data(&new.to_bytes()) {
            Ok(()) => {
                pass.note(person, &done, view);
                Ok(Done::Written)
            }
            // They are about to join, and the login has them.
            Err(why) if why.code() == ErrorCode::WrongPhase => Ok(Done::Later),
            Err(why) => Err(why),
        }
    }

    /// Takes over somebody in the game, on their owner.
    fn take_over_here(&self, pass: &Arc<Pass>, player: Uuid, brought: Brought) -> Result<()> {
        let (me, pass) = (self.clone(), Arc::clone(pass));
        scheduler::run_on(On::of_entity(player), 0, move |ctx| {
            me.change(ctx, player, |record, view| {
                me.bring_over(&pass, (ctx, player), record, &brought, view)?;
                // They have it already, so another import would double what they use.
                record.play();
                Ok(None)
            });
            Ok(())
        })
        .map(drop)
    }

    fn bring_over(
        &self,
        pass: &Pass,
        (ctx, player): (&Ctx<'_>, Uuid),
        record: &mut Record,
        brought: &Brought,
        view: &View,
    ) -> Result<()> {
        let id = player.to_u128();
        // The login has them already. Whoever has to be alive for it gets it when they have left.
        if record.has_import(pass.import) || !self.catch_up_first(ctx, player, record, view)? {
            return Ok(());
        }
        let done = record.bring(brought, pass.import, &now(view));
        if done.came != Came::Yes {
            lock(&pass.without).insert(id);
        }
        if let Some(person) = pass.person(id) {
            // The report is a file, which no tick waits for.
            let (me, person) = (self.clone(), person.clone());
            let Some(pass) = lock(&me.0.importing).clone() else {
                return Ok(());
            };
            let asked = scheduler::run_async(move || pass.note(&person, &done, &me.view()));
            if let Err(why) = asked {
                trouble::note("the report of an import", &why);
            }
        }
        Ok(())
    }

    /// Reads for somebody who logs in what an import that is on its way has for them, on the login's own
    /// thread. The record is what they will have then.
    pub(super) fn read_import(
        &self,
        player: Uuid,
        saved: &Compound,
        record: &mut Record,
    ) -> Option<Brought> {
        let pass = lock(&self.0.importing).clone()?;
        let person = pass.person(player.to_u128())?;
        if record.has_import(pass.import) {
            return None;
        }
        let view = self.view();
        let brought = {
            let goods = self.goods().ok()?;
            let mut seen = Seen::default();
            pass.read(person, saved, &view, &mut Stock::new(goods, &mut seen))
        };
        record.bring(&brought, pass.import, &now(&view));
        Some(brought)
    }

    /// Gives somebody who has joined what their login has read.
    pub(super) fn bring_import(
        &self,
        (ctx, player): (&Ctx<'_>, Uuid),
        record: &mut Record,
        brought: &Brought,
        view: &View,
    ) -> Result<()> {
        let pass = lock(&self.0.importing).clone();
        pass.map_or(Ok(()), |pass| {
            self.bring_over(&pass, (ctx, player), record, brought, view)
        })
    }
}

/// How far an import is with somebody.
enum Standing {
    /// It survives a crash.
    Safe,
    /// The server still has to write it.
    OnItsWay,
    /// They have left without it.
    Missing,
}

fn standing(id: u128, import: Import) -> Standing {
    let one = OfflinePlayer::of(Uuid::from_u128(id));
    let saved = one.saved_data().ok().flatten();
    let saved = saved.and_then(|data| Compound::from_bytes(&data).ok());
    let has_it = saved.is_some_and(|saved| data::saved_record(&saved).has_import(import));
    if has_it && one.data_on_disk().unwrap_or(false) {
        Standing::Safe
    } else if has_it || Player::new(one.uuid).position().is_ok() {
        Standing::OnItsWay
    } else {
        Standing::Missing
    }
}
