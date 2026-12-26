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
//!   server, `money <player>` answers what they have
//! - `/neighbour ticks`: the longest tick since this was asked last, also on a server without
//!   SoulWorlds
//!
//! What it hears of worlds stands in `heard.txt` in its folder as well, at once: what the console was
//! told last is lost when the server is killed.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulkit_api::sdk::abi::worlds::environment;
use soulkit_api::sdk::prelude::*;
use soulkit_api::sdk::services::{EconomyProvider, Outcome, Refusal, ServicePriority};
use soulkit_api::sdk::{
    ChunkHold, Concurrent, ConcurrentPlugin, Error, data_dir, export_plugin, info, scheduler,
    services,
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

/// Money in memory, by player.
#[derive(Clone, Default)]
struct Bank(Arc<Mutex<HashMap<Uuid, f64>>>);

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Bank {
    fn change(&self, account: Uuid, by: f64) -> Outcome {
        let mut all = lock(&self.0);
        let has = all.entry(account).or_default();
        if *has + by < 0.0 {
            return Outcome::refused(Refusal::InsufficientFunds, Some(*has));
        }
        *has += by;
        Outcome::done(*has)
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
        Ok(lock(&self.0).get(&account).copied().unwrap_or_default())
    }

    fn deposit(&self, account: Uuid, _: &str, amount: f64) -> Result<Outcome> {
        Ok(self.change(account, amount))
    }

    fn withdraw(&self, account: Uuid, _: &str, amount: f64) -> Result<Outcome> {
        Ok(self.change(account, -amount))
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
                lock(&self.bank.0).insert(account, amount.parse().unwrap_or_default());
                services::register_economy(ServicePriority::Normal, self.bank.clone())?;
                Ok(format!("{name} has {amount}"))
            }
            "money" => {
                let has = self.bank.balance(Player::find(rest)?.uuid(), "")?;
                Ok(format!("{rest} has {has}"))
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

impl ConcurrentPlugin for Neighbour {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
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
            info!("{line}");
            note(&line)?;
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
}

export_plugin!(concurrent Neighbour);
