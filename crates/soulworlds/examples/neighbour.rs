//! Another plugin on the server, for `scripts/trial_outside.py`. It uses what `soulworlds-api` offers
//! and nothing else, claims the worlds `round_*` and writes every event of SoulWorlds to the
//! console: `heard <what> <world>…`. Its command has answers that begin with `neighbour: `:
//!
//! - `/neighbour refuse <what> <world>` refuses that from now on, with a reason; without words, nothing
//! - `/neighbour sleep <milliseconds>`: so long it thinks about each question
//! - `/neighbour follow <milliseconds|never|nothing>`: so long it follows in the background what has
//!   become of a world, and SoulWorlds waits; then `followed <what> <world>` stands in `heard.txt`
//! - `/neighbour read <player|nobody> <text>` answers the text with its placeholders replaced
//! - `/neighbour create <world>`: a flat world beside the others
//! - `/neighbour unload <world>` unloads one, whoever is on the way there
//! - `/neighbour hold <world>` keeps a chunk of it loaded, `release` lets go of all
//! - `/neighbour bank <player> <amount>` gives somebody so much money and becomes the economy of the
//!   server, `money <player>` answers what they have. It takes payments with a number, writes all of
//!   it to `bank.txt` and is the economy again after a restart
//! - `/neighbour books <milliseconds>`: so much later than a payment its file is written
//! - `/neighbour ticks`: the longest tick since this was asked last, also on a server without
//!   SoulWorlds
//!
//! Its generator `nearby` offers the id `islands`.
//!
//! What it hears of worlds stands in `heard.txt` in its folder as well, at once: what the console was
//! told last is lost when the server is killed.

use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulkit_api::sdk::abi::slots::GenStepMask;
use soulkit_api::sdk::abi::worlds::environment;
use soulkit_api::sdk::prelude::*;
use soulkit_api::sdk::services::{
    EconomyProvider, NumberedEconomyProvider, NumberedPayment, Outcome, PaymentKind, PaymentState,
    Refusal, ServicePriority,
};
use soulkit_api::sdk::slots::{self, ChunkGenerator, GenChunkView};
use soulkit_api::sdk::{
    ChunkHold, Concurrent, ConcurrentPlugin, Error, ErrorCode, data_dir, export_plugin, info,
    scheduler, services,
};
use soulworlds_api::{
    ASK, Claim, INVENTORY, PORTAL, PROPERTY, TRAVEL, WORLD, World as Named, claim_worlds, follow,
    refuse,
};

/// The plugin.
#[derive(Default)]
struct Neighbour {
    /// What is refused, `delete arena`.
    refused: Mutex<String>,
    /// How long it thinks, in milliseconds.
    sleeps: AtomicU64,
    /// How long it follows, in milliseconds.
    follows: Mutex<Option<u64>>,
    /// The chunks it keeps loaded.
    holds: Mutex<Vec<ChunkHold>>,
    bank: Bank,
    /// When this tick began.
    began: Mutex<Option<Instant>>,
    /// The longest one, in µs.
    longest: AtomicU64,
}

/// Money by player, and the payments that were made.
#[derive(Clone, Default)]
struct Bank(Arc<Mutex<Books>>);

#[derive(Clone, Default)]
struct Books {
    balances: HashMap<Uuid, f64>,
    /// What each payment was.
    made: HashMap<Uuid, String>,
    /// The payments the file has.
    written: HashSet<Uuid>,
    /// So much later the file is written.
    delay: Duration,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Books {
    fn change(&mut self, account: Uuid, by: f64) -> Outcome {
        let has = self.balances.entry(account).or_default();
        if *has + by < 0.0 {
            return Outcome::refused(Refusal::InsufficientFunds, Some(*has));
        }
        *has += by;
        Outcome::done(*has)
    }

    fn write(&mut self) -> std::io::Result<()> {
        let folder = data_dir().map_err(std::io::Error::other)?;
        std::fs::create_dir_all(&folder)?;
        let mut text = Vec::new();
        for (account, has) in &self.balances {
            writeln!(text, "has {} {has}", account.to_u128())?;
        }
        for (id, what) in &self.made {
            writeln!(text, "made {} {what}", id.to_u128())?;
        }
        let new = folder.join("bank.new");
        let mut file = File::create(&new)?;
        file.write_all(&text)?;
        file.sync_all()?;
        std::fs::rename(new, folder.join("bank.txt"))?;
        File::open(folder)?.sync_all()?;
        self.written = self.made.keys().copied().collect();
        Ok(())
    }

    fn read(text: &str) -> Self {
        let mut books = Self::default();
        for line in text.lines() {
            let mut words = line.splitn(3, ' ');
            let (kind, id, rest) = (words.next(), words.next(), words.next());
            let id = id.and_then(|id| id.parse().ok()).map(Uuid::from_u128);
            let Some((id, rest)) = id.zip(rest) else {
                continue;
            };
            if kind == Some("has") {
                books.balances.insert(id, rest.parse().unwrap_or_default());
            } else {
                books.made.insert(id, rest.to_owned());
                books.written.insert(id);
            }
        }
        books
    }
}

impl Bank {
    /// Writes the file now, or as much later as it is told.
    fn save(&self, mut books: MutexGuard<'_, Books>) {
        if books.delay.is_zero() {
            if let Err(error) = books.write() {
                info!("neighbour has no books: {error}");
            }
            return;
        }
        let (me, delay) = (self.clone(), books.delay);
        drop(books);
        let _ = scheduler::run_async(move || {
            std::thread::sleep(delay);
            let _ = lock(&me.0).write();
        });
    }

    fn move_money(&self, account: Uuid, by: f64) -> Outcome {
        let mut books = lock(&self.0);
        let outcome = books.change(account, by);
        self.save(books);
        outcome
    }
}

impl EconomyProvider for Bank {
    fn name(&self) -> String {
        "neighbour".to_owned()
    }

    fn currency_name(&self, _: &str, _: bool) -> String {
        "coins".to_owned()
    }

    fn format(&self, _: &str, amount: f64) -> String {
        format!("{amount} coins")
    }

    fn has_account(&self, _: Uuid) -> bool {
        true
    }

    fn create_account(&self, _: Uuid) -> Result<()> {
        Ok(())
    }

    fn balance(&self, account: Uuid, _: &str) -> Result<f64> {
        let has = lock(&self.0).balances.get(&account).copied();
        Ok(has.unwrap_or_default())
    }

    fn deposit(&self, account: Uuid, _: &str, amount: f64) -> Result<Outcome> {
        Ok(self.move_money(account, amount))
    }

    fn withdraw(&self, account: Uuid, _: &str, amount: f64) -> Result<Outcome> {
        Ok(self.move_money(account, -amount))
    }
}

impl NumberedEconomyProvider for Bank {
    fn pay(&self, id: Uuid, payment: &NumberedPayment<'_>) -> Result<Outcome> {
        let mut books = lock(&self.0);
        let what = format!("{payment:?}");
        if let Some(earlier) = books.made.get(&id) {
            return if *earlier == what {
                Ok(Outcome::refused(Refusal::AlreadyDone, None))
            } else {
                Err(Error::new(ErrorCode::InvalidArgument, "another payment"))
            };
        }
        let outcome = match payment.kind {
            PaymentKind::Deposit(to) => books.change(to, payment.amount),
            PaymentKind::Withdraw(from) => books.change(from, -payment.amount),
            PaymentKind::Transfer { .. } => return Err(Error::new(ErrorCode::Unsupported, "none")),
        };
        if outcome.refused.is_none() {
            books.made.insert(id, what);
            self.save(books);
        }
        Ok(outcome)
    }

    fn payment(&self, id: Uuid) -> PaymentState {
        let books = lock(&self.0);
        if books.written.contains(&id) {
            PaymentState::Saved
        } else if books.made.contains_key(&id) {
            PaymentState::Pending
        } else {
            PaymentState::No
        }
    }
}

/// Writes down at once what was heard.
fn note(line: &str) -> Result<()> {
    let folder = data_dir()?;
    let write = || {
        std::fs::create_dir_all(&folder)?;
        let mut file = OpenOptions::new();
        let mut file = file
            .create(true)
            .append(true)
            .open(folder.join("heard.txt"))?;
        file.write_all(format!("{line}\n").as_bytes())
    };
    write().map_err(|error| Error::msg(error.to_string()))
}

fn named(world: Option<&Named>) -> String {
    let named = |world: &Named| format!("{} {:?}", world.name, world.identity.map(Uuid::to_u128));
    world.map_or_else(|| "nothing".to_owned(), named)
}

impl Neighbour {
    fn answer(&self, line: &str) -> Result<String> {
        let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
        match what {
            "refuse" => {
                let mut refused = lock(&self.refused);
                rest.clone_into(&mut refused);
                Ok(format!("refuses {rest}"))
            }
            "sleep" => {
                self.sleeps
                    .store(rest.parse().unwrap_or_default(), Ordering::Relaxed);
                Ok(format!("sleeps {rest}"))
            }
            "follow" => {
                // Never is longer than anybody waits.
                *lock(&self.follows) = match rest {
                    "nothing" => None,
                    "never" => Some(40_000),
                    rest => rest.parse().ok(),
                };
                Ok(format!("follows {rest}"))
            }
            "read" => {
                let (name, text) = rest.split_once(' ').unwrap_or((rest, ""));
                let player = match name {
                    "nobody" => None,
                    name => Some(Player::find(name)?.uuid()),
                };
                services::resolve_placeholders(player, text)
            }
            "create" => {
                World::create(rest, environment::NORMAL, "flat", Some(1))?;
                Ok(format!("created {rest}"))
            }
            "unload" => {
                World::find(rest)?.unload(false)?;
                Ok(format!("unloads {rest}"))
            }
            "hold" => {
                let hold = World::find(rest)?.hold_chunk(40, 40, true, |_| {
                    info!("neighbour holds a chunk");
                    Ok(())
                })?;
                lock(&self.holds).push(hold);
                Ok(format!("asks for a chunk of {rest}"))
            }
            "release" => {
                lock(&self.holds).clear();
                Ok("lets go".to_owned())
            }
            "bank" => {
                let (name, amount) = rest.split_once(' ').unwrap_or((rest, ""));
                let account = Player::find(name)?.uuid();
                let mut books = lock(&self.bank.0);
                let amount = amount.parse().unwrap_or_default();
                books.balances.insert(account, amount);
                self.bank.save(books);
                services::register_numbered_economy(ServicePriority::Normal, self.bank.clone())?;
                Ok(format!("{name} has {amount}"))
            }
            "money" => {
                let has = self.bank.balance(Player::find(rest)?.uuid(), "")?;
                Ok(format!("{rest} has {has}"))
            }
            "books" => {
                let delay = rest.parse().unwrap_or_default();
                lock(&self.bank.0).delay = Duration::from_millis(delay);
                Ok(format!("writes {delay} ms later"))
            }
            "ticks" => {
                let longest = self.longest.swap(0, Ordering::Relaxed);
                Ok(format!(
                    "longest tick {}.{:03} ms",
                    longest / 1000,
                    longest % 1000
                ))
            }
            _ => Ok(format!("unknown: {what}")),
        }
    }
}

/// A generator that leaves its worlds empty.
struct Nothing;

impl ChunkGenerator for Nothing {
    fn steps(&self) -> GenStepMask {
        GenStepMask {
            size: 0,
            built_in: 0,
            plugin: 0,
        }
    }

    fn step(&self, _: u32, _: &mut [GenChunkView<'_>]) -> Result<()> {
        Ok(())
    }
}

impl ConcurrentPlugin for Neighbour {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        slots::generator("nearby", false, |_| Ok(Box::new(Nothing)))?;
        slots::generator_ids("nearby", &["islands"])?;
        ASK.listen(load, |this: &Self, ctx, asked| {
            let what = format!("{} {}", asked.what, asked.name);
            info!("asked {what} from {}", named(asked.from.as_ref()));
            std::thread::sleep(Duration::from_millis(this.sleeps.load(Ordering::Relaxed)));
            let refused = lock(&this.refused);
            let is_refused = *refused == what;
            drop(refused);
            if is_refused {
                refuse(ctx, asked, "A match is on.");
            }
            Ok(())
        })?;
        // With fields, as a plugin in another language hears it.
        let world = WORLD.with_fields().ok_or(Error::msg("it has no fields"))?;
        world.listen(load, |this: &Self, ctx, world| {
            let line = format!(
                "heard {} {} {:?} loaded {} from {} left {} kept {:?} back {:?} last {}",
                world.change.word(),
                world.name,
                world.identity.map(Uuid::to_u128),
                world.loaded,
                named(world.from.as_ref()),
                named(world.left.as_ref()),
                world.kept,
                world.back,
                world.last
            );
            // Whoever sees it on the console may kill the server at once.
            note(&line)?;
            info!("{line}");
            let follows = *lock(&this.follows);
            if let Some(follows) = follows {
                let following = follow(ctx, world);
                let line = format!("followed {} {}", world.change.word(), world.name);
                scheduler::run_async(move || {
                    std::thread::sleep(Duration::from_millis(follows));
                    // It is on the disk before SoulWorlds hears of it.
                    let _ = note(&line);
                    drop(following);
                })?;
            }
            Ok(())
        })?;
        load.on::<event::TickStart>().handle(|this: &Self, _, _| {
            *lock(&this.began) = Some(Instant::now());
            Ok(())
        })?;
        load.on::<event::TickEnd>().handle(|this: &Self, _, _| {
            if let Some(began) = lock(&this.began).take() {
                let took = u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX);
                this.longest.fetch_max(took, Ordering::Relaxed);
            }
            Ok(())
        })?;
        PROPERTY.listen(load, |_, _, one| {
            let (before, now) = (&one.before, &one.value);
            info!("heard {} of {}: {before:?} {now:?}", one.property, one.name);
            Ok(())
        })?;
        TRAVEL.listen(load, |_, _, one| {
            let portal = one.portal.as_deref().unwrap_or("nothing");
            let (from, to) = (&one.from.name, &one.name);
            info!("heard travel from {from} to {to} through {portal}");
            Ok(())
        })?;
        PORTAL.listen(load, |_, _, one| {
            info!(
                "heard portal {} in {}: {}",
                one.portal, one.name, one.action
            );
            Ok(())
        })?;
        INVENTORY.listen(load, |_, _, one| {
            info!("heard inventory of {:?} in {}", one.groups, one.name);
            Ok(())
        })?;
        let line =
            Command::argument("line", ArgType::GreedyString).executes(|this: &Self, _, given| {
                let text = this.answer(given.string("line").unwrap_or_default())?;
                given.reply(&Text::plain(format!("neighbour: {text}")))?;
                Ok(1)
            });
        load.command(Command::literal("neighbour").requires_level(2).then(line))?;
        claim_worlds(load, "neighbour", [Claim::new("round_*").group("games")])?;
        Ok(Self::default())
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        if let Ok(text) = std::fs::read_to_string(data_dir()?.join("bank.txt")) {
            *lock(&self.bank.0) = Books::read(&text);
            services::register_numbered_economy(ServicePriority::Normal, self.bank.clone())?;
        }
        Ok(())
    }
}

export_plugin!(concurrent Neighbour);
