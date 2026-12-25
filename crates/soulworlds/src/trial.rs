//! `/worldstrial`, with which `scripts/trial_works.py` does work on worlds as long as they have no
//! commands: `create <name> [<kind>]`, `import <name>`, `load <name>`, `unload <name>`,
//! `empty <name>` (players leave first), `drop <name>` (without saving), `remove <name>`, `list`,
//! `ticks`: the longest one since the last time this was asked.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, info};
use soulworlds_core::name::new_world;
use soulworlds_core::view::{Status, Why};
use soulworlds_core::work::{
    Check, Create, Import, Load as Open, Operation, People, Remove, Unload,
};
use soulworlds_core::world::{Entry, Environment};

use crate::plugin::SoulWorlds;
use crate::works::Works;

/// When this tick began.
static BEGAN: Mutex<Option<Instant>> = Mutex::new(None);
/// The longest one, in µs.
static LONGEST: AtomicU64 = AtomicU64::new(0);

fn lock() -> MutexGuard<'static, Option<Instant>> {
    BEGAN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Registers it.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>) -> Result<()> {
    type Words = Command<SoulWorlds, Concurrent>;
    let line = Words::argument("line", ArgType::GreedyString).executes(|plugin, _, given| {
        let line = given.string("line").unwrap_or_default();
        let words: Vec<_> = line.split(' ').collect();
        if words == ["ticks"] {
            let longest = LONGEST.swap(0, Ordering::Relaxed);
            info!("longest tick {}.{:03} ms", longest / 1000, longest % 1000);
            return Ok(1);
        }
        if words == ["list"] {
            list(plugin);
            return Ok(1);
        }
        let asked = operation(plugin, &words).and_then(|one| {
            let refused = plugin.works.ask(one, Sender::Console);
            refused.map_err(|why| plugin.worlds.tell(Sender::Console, why))
        });
        Ok(asked.is_ok().into())
    });
    let words = Words::literal("worldstrial").requires_level(4).then(line);
    load.command(words)?;
    // What the server does with worlds between the ticks of the worlds lies between these two.
    load.on::<event::TickStart>().handle(|_, _, _| {
        *lock() = Some(Instant::now());
        Ok(())
    })?;
    load.on::<event::TickEnd>().handle(|_, _, _| {
        if let Some(began) = lock().take() {
            let took = u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX);
            LONGEST.fetch_max(took, Ordering::Relaxed);
        }
        Ok(())
    })?;
    Ok(())
}

fn operation(plugin: &SoulWorlds, words: &[&str]) -> std::result::Result<Box<dyn Operation>, ()> {
    let (what, name) = (words[0], *words.get(1).ok_or(())?);
    let (name, key) = new_world(name).map_err(|why| {
        plugin.worlds.tell(Sender::Console, why.message());
    })?;
    let kind = match words.get(2) {
        Some(&"nether") => Environment::Nether,
        Some(&"end") => Environment::End,
        _ => Environment::Normal,
    };
    let entry = || {
        let mut entry = Entry::new(&*name, key.clone(), kind);
        if let Some(generator) = words.get(3) {
            entry.generator = (*generator).into();
        }
        entry
    };
    let unload = |people| Unload::new(key.clone(), &name, people);
    Ok(match what {
        "create" => Box::new(Create::new(entry(), Works::draw_seed())),
        "import" => Box::new(Import::new(entry(), Check::Folder)),
        "load" => Box::new(Open::new(key.clone(), &name, Check::Folder)),
        "unload" => Box::new(unload(People::Stay)),
        "empty" => Box::new(unload(People::Leave)),
        "drop" => Box::new(unload(People::Leave).without_saving()),
        "remove" => Box::new(Remove::new(unload(People::Leave))),
        _ => {
            plugin.worlds.tell(Sender::Console, Message::text("?"));
            return Err(());
        }
    })
}

fn list(plugin: &SoulWorlds) {
    let view = Arc::clone(&plugin.worlds.view());
    for world in view.worlds() {
        let entry = &world.entry;
        let identity = entry.identity.map_or(0, |identity| identity.0);
        let status = match &world.status {
            Status::Unloaded(Why::NotYet) => "Waiting",
            Status::Unloaded(_) => "Unloaded",
            Status::Opening => "Opening",
            Status::Open(_) => "Open",
            Status::Closing(_) => "Closing",
        };
        info!("world {} {status} {identity:032x}", entry.key.short());
    }
    info!("world end");
}
