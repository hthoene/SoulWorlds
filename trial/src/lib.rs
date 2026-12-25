//! Answers what docs/architecture.md, section 16, leaves open for package SW2. A throwaway: it records
//! what the server's thread does in each tick and has a command, `/trial`, for each thing to try.
//!
//! `/trial …`, each answers with a line `trial: …` on the console:
//! - `create <name> <normal|nether|end> <generator|-> <seed|->`, `load <name>`; with `aside` before it
//!   the call is made beside the tick
//! - `unload <name> <save|drop> [then <what>]`: `then` is done in the first callback in which
//!   `World::find` no longer knows it: `move <to>`, `movekill <to>`, `delete`, or a `create …` line
//! - `move <from> <to>`, `delete <name>`: at once, on the server's thread
//! - `send <player> <world> <y>`, `refuse <name|->`, `about <world>`
//! - `respawn <player> [<snbt>]`, `fill <player> <plain|rich>`, `sets <player> <plain|rich> <count>`, `save <player>`
//! - `mark <words>`, `dump <file>`

use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use soulshale_plugin::abi::{
    self, data_type,
    inventories::{Holder, holder},
    item_stack,
    worlds::{environment, world_create_flag},
};
use soulshale_plugin::prelude::*;
use soulshale_plugin::{
    BlockPos, Concurrent, Ctx, ItemStack, Location, NewWorld, Owner, Vec3, World, WorldHandle, event, info,
    raw, scheduler,
};

/// What the calling thread has used so far.
#[derive(Clone, Copy, Default)]
struct Used {
    wall: u64,
    /// Its time on a processor.
    cpu: u64,
    /// Its time waiting for one, because others had them all.
    queue: u64,
    disk: Disk,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Disk {
    syncs: u64,
    sync_ns: u64,
    opens: u64,
    writes: u64,
    renames: u64,
    removes: u64,
    other_ns: u64,
    /// Of all threads.
    all_syncs: u64,
}

fn clock(which: libc::clockid_t) -> u64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `t` is valid for the call.
    unsafe { libc::clock_gettime(which, &raw mut t) };
    t.tv_sec.unsigned_abs() * 1_000_000_000 + t.tv_nsec.unsigned_abs()
}

fn disk() -> Disk {
    static FOUND: std::sync::OnceLock<Option<unsafe extern "C" fn(*mut Disk)>> = std::sync::OnceLock::new();
    let read = FOUND.get_or_init(|| {
        // SAFETY: disk.c defines the function with this signature.
        unsafe {
            let at = libc::dlsym(libc::RTLD_DEFAULT, c"trial_disk".as_ptr());
            (!at.is_null()).then(|| std::mem::transmute::<*mut libc::c_void, unsafe extern "C" fn(*mut Disk)>(at))
        }
    });
    let mut out = Disk::default();
    if let Some(read) = read {
        // SAFETY: `out` is valid for the call.
        unsafe { read(&raw mut out) };
    }
    out
}

impl Used {
    fn now() -> Used {
        // Before the disk's numbers, so that this read is not among them.
        let disk = disk();
        let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
        let queue = text.split(' ').nth(1).and_then(|n| n.parse().ok()).unwrap_or_default();
        Used { wall: clock(libc::CLOCK_MONOTONIC), cpu: clock(libc::CLOCK_THREAD_CPUTIME_ID), queue, disk }
    }

    /// `wall cpu queue syncs sync opens writes renames removes files all-syncs`, times in µs. The own look at
    /// the thread opens one file, which is taken off.
    fn since(self, before: Used) -> String {
        let us = |now: u64, then: u64| now.saturating_sub(then) / 1000;
        let (a, b) = (self.disk, before.disk);
        format!(
            "{},{},{},{},{},{},{},{},{},{},{}",
            us(self.wall, before.wall),
            us(self.cpu, before.cpu),
            us(self.queue, before.queue),
            a.syncs - b.syncs,
            us(a.sync_ns, b.sync_ns),
            (a.opens - b.opens).saturating_sub(1),
            a.writes - b.writes,
            a.renames - b.renames,
            a.removes - b.removes,
            us(a.other_ns, b.other_ns),
            a.all_syncs - b.all_syncs,
        )
    }
}

/// What a tick has cost so far: `(when it began, what it had used, its first part)`.
#[derive(Default)]
struct Open {
    began: Used,
    first: String,
    /// What was used between the end of the last tick and this one, sleeping included.
    gap: String,
    ended: Used,
    /// When a world was told to go in this tick: from there to the next look the server does nothing else.
    leaving: Option<Used>,
    left: String,
}

impl Open {
    fn look(&mut self) {
        if let Some(before) = self.leaving.take() {
            self.left = Used::now().since(before);
        }
    }
}

struct Waiting {
    name: String,
    then: String,
    asked: Instant,
}

#[derive(Default)]
struct Shared {
    tick: AtomicU64,
    open: Mutex<Open>,
    ticks: Mutex<String>,
    waiting: Mutex<Vec<Waiting>>,
    refused: Mutex<String>,
}

fn micros() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()
}

impl Shared {
    /// On the console and between the ticks of the record.
    fn say(&self, what: &str) {
        info!("trial: {what}");
        let tick = self.tick.load(Relaxed);
        writeln!(self.ticks.lock().unwrap(), "mark,{tick},{},{what}", micros()).unwrap();
    }

    /// Does something on this thread and says what it cost.
    fn timed<T>(&self, what: &str, f: impl FnOnce() -> Result<T>) -> Option<T> {
        let before = Used::now();
        let done = f();
        let cost = Used::now().since(before);
        match done {
            Ok(value) => {
                self.say(&format!("{what} ok {cost}"));
                Some(value)
            }
            Err(e) => {
                self.say(&format!("{what} failed {cost} {e}"));
                None
            }
        }
    }

    fn look(&self) {
        let gone: Vec<Waiting> = {
            let mut waiting = self.waiting.lock().unwrap();
            waiting.extract_if(.., |one| World::find(&one.name).is_err()).collect()
        };
        for Waiting { name, then, asked } in gone {
            self.say(&format!("gone {name} after {} ms", asked.elapsed().as_millis()));
            let words: Vec<&str> = then.split(' ').collect();
            match words[..] {
                ["move", to] => self.rename(&folder(&name), Path::new(to)),
                ["movekill", to] => {
                    let done = std::fs::rename(folder(&name), to);
                    // SAFETY: ends this process, nothing else.
                    unsafe { libc::kill(libc::getpid(), if done.is_ok() { libc::SIGKILL } else { libc::SIGTERM }) };
                }
                ["delete"] => drop(self.timed(&format!("delete {name}"), || World::delete(&name))),
                ["create", ..] => self.create(&words[1..]),
                _ => {}
            }
        }
    }

    fn rename(&self, from: &Path, to: &Path) {
        let what = format!("move {} {}", from.display(), to.display());
        self.timed(&what, || {
            std::fs::rename(from, to).map_err(|e| soulshale_plugin::Error::new(soulshale_plugin::ErrorCode::InvalidArgument, e.to_string()))
        });
    }

    fn create(&self, words: &[&str]) {
        let [name, kind, generator, seed] = *words else {
            return self.say("create <name> <normal|nether|end> <generator|-> <seed|->");
        };
        let kind = match kind {
            "nether" => environment::NETHER,
            "end" => environment::THE_END,
            _ => environment::NORMAL,
        };
        let mut new = NewWorld::new(name).environment(kind);
        if generator != "-" {
            new = new.generator(generator);
        }
        if let Ok(seed) = seed.parse() {
            new = new.seed(seed);
        }
        self.timed(&format!("create {name}"), || new.create());
    }
}

/// Where the server keeps a new world.
fn folder(name: &str) -> std::path::PathBuf {
    Path::new("world/dimensions/minecraft").join(name)
}

fn inventory(player: Uuid) -> Holder {
    Holder {
        size: abi::size_of::<Holder>(),
        kind: holder::ENTITY,
        entity: player,
        pos: BlockPos { x: 0, y: 0, z: 0 },
        world: WorldHandle { index: 0, generation: 0 },
        container: 0,
    }
}

fn read(ctx: &Ctx<'_>, player: Uuid) -> Result<Vec<ItemStack>> {
    let mut out = vec![item_stack::EMPTY; 41];
    raw::inventories::slots(ctx, &inventory(player), 0, &mut out)?;
    Ok(out.into_iter().map(ItemStack::from_handle).collect())
}

fn write(ctx: &Ctx<'_>, player: Uuid, stacks: &[ItemStack]) -> Result<()> {
    let handles: Vec<_> = stacks.iter().map(ItemStack::handle).collect();
    raw::inventories::set_slots(ctx, &inventory(player), 0, &handles)
}

fn pack(stacks: &[ItemStack]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    for stack in stacks {
        let bytes = if stack.is_empty() { Vec::new() } else { stack.to_nbt()? };
        out.extend(u32::try_from(bytes.len()).unwrap().to_le_bytes());
        out.extend(bytes);
    }
    Ok(out)
}

fn unpack(mut bytes: &[u8]) -> Result<Vec<ItemStack>> {
    let mut out = Vec::new();
    while let Some((size, rest)) = bytes.split_first_chunk::<4>() {
        let (one, rest) = rest.split_at(u32::from_le_bytes(*size) as usize);
        out.push(if one.is_empty() { ItemStack::from_handle(item_stack::EMPTY) } else { ItemStack::from_nbt(one)? });
        bytes = rest;
    }
    Ok(out)
}

/// 41 slots: blocks and tools as players carry them, or each with a name, lore and enchantments.
fn stacks(rich: bool, salt: usize) -> Result<Vec<ItemStack>> {
    const ARMOUR: [&str; 5] = ["diamond_boots", "diamond_leggings", "diamond_chestplate", "diamond_helmet", "shield"];
    const PLAIN: [&str; 6] = ["stone", "oak_log", "cooked_beef", "torch", "iron_ingot", "dirt"];
    (0..41_usize)
        .map(|slot| {
            let worn = slot.checked_sub(36).map(|at| ARMOUR[at]);
            let kind = worn.unwrap_or(if rich { "diamond_sword" } else { PLAIN[(slot + salt) % 6] });
            let stack = ItemStack::of(kind, if rich || worn.is_some() { 1 } else { u32::try_from((slot * 7 + salt * 13) % 64 + 1).unwrap() })?;
            if rich {
                stack.set_component("minecraft:custom_name", &format!("{{text:\"Blade of the {}th king\",color:\"gold\"}}", salt * 7919 + slot * 31))?;
                stack.set_component("minecraft:lore", "[{text:\"Found below the old mill\"},{text:\"Bound to its owner\",color:\"gray\"}]")?;
                stack.set_component("minecraft:enchantments", "{\"minecraft:unbreaking\":3,\"minecraft:mending\":1}")?;
                stack.set_component("minecraft:damage", &format!("{}", slot + 1))?;
            }
            Ok(stack)
        })
        .collect()
}

const KEY: &str = "worldstrial:sets";

/// One change of inventories, as section 7.2 has it, with so many sets in the record.
fn change(this: &Shared, ctx: &Ctx<'_>, player: Uuid, rich: bool, count: usize) -> Result<()> {
    let one = pack(&read(ctx, player)?)?;
    let mut record = Vec::new();
    for salt in 0..count {
        // The first is what the player carries, so that it can take its place.
        record.extend(pack(&stacks(rich, salt)?)?);
    }
    let them = ctx.entity(player);
    if count == 0 {
        them.remove_data(KEY)?;
        this.say("sets 0");
        return Ok(());
    }
    them.set_data(KEY, data_type::BYTE_ARRAY, &record)?;
    let mut parts = [0_u64; 6];
    const ROUNDS: u64 = 50;
    for _ in 0..ROUNDS {
        // The time on the processor: others on this machine would count otherwise.
        let mut last = clock(libc::CLOCK_THREAD_CPUTIME_ID);
        let mut lap = |at: usize| {
            parts[at] += clock(libc::CLOCK_THREAD_CPUTIME_ID) - last;
            last = clock(libc::CLOCK_THREAD_CPUTIME_ID);
        };
        let worn = read(ctx, player)?;
        lap(0);
        let packed = pack(&worn)?;
        lap(1);
        let (_, mut record) = them.data(KEY)?.unwrap_or_default();
        lap(2);
        let other = unpack(&record[..packed.len()])?;
        lap(3);
        write(ctx, player, &other)?;
        lap(4);
        record[..packed.len()].copy_from_slice(&packed);
        them.set_data(KEY, data_type::BYTE_ARRAY, &record)?;
        lap(5);
    }
    let [read, pack, get, unpack, write, put] = parts.map(|ns| ns / ROUNDS / 100);
    this.say(&format!(
        "sets {count} the first {} bytes, all {}, 0.1 µs: read {read} pack {pack} get {get} unpack {unpack} write {write} put {put}",
        one.len(),
        record.len()
    ));
    Ok(())
}

fn about(name: &str) -> Result<String> {
    let mut text = String::new();
    World::find(name)?.info(|i| {
        // SAFETY: the host's strings are valid during the call.
        let place = unsafe { i.dimension_dir.to_str() }.unwrap_or_default();
        text = format!("{name} uid {:032x} flags {} seed {} kind {} in {place}", i.uid.to_u128(), i.flags, i.seed, i.environment);
    })?;
    Ok(text)
}

fn on_player(name: &str, f: impl FnOnce(&Ctx<'_>, Uuid) -> Result<()> + Send + 'static) -> Result<()> {
    let player = Player::find(name)?.uuid();
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| f(ctx, player))?;
    Ok(())
}

fn obey(this: &Arc<Shared>, line: &str) -> Result<()> {
    let words: Vec<&str> = line.split(' ').collect();
    match words[..] {
        ["create", ..] => this.create(&words[1..]),
        ["aside", "create", ..] => {
            let (this, line) = (this.clone(), line.to_owned());
            scheduler::run_async(move || this.create(&line.split(' ').skip(2).collect::<Vec<_>>()))?;
        }
        ["load", name] => drop(this.timed(&format!("load {name}"), || NewWorld::new(name).flags(world_create_flag::EXISTING).create())),
        ["aside", "load", name] => {
            let (this, name) = (this.clone(), name.to_owned());
            scheduler::run_async(move || {
                this.timed(&format!("load {name}"), || NewWorld::new(&name).flags(world_create_flag::EXISTING).create());
            })?;
        }
        ["unload", name, how, ..] => {
            let then = line.split_once(" then ").map_or("", |(_, then)| then).to_owned();
            let world = World::find(name)?;
            if this.timed(&format!("unload {name}"), || world.unload(how == "save")).is_some() {
                this.waiting.lock().unwrap().push(Waiting { name: name.to_owned(), then, asked: Instant::now() });
            }
        }
        ["move", from, to] => this.rename(Path::new(from), Path::new(to)),
        ["delete", name] => drop(this.timed(&format!("delete {name}"), || World::delete(name))),
        ["send", player, world, y] => {
            let to = Location { world: World::find(world)?.0, pos: Vec3 { x: 0.5, y: y.parse().unwrap(), z: 0.5 }, yaw: 0.0, pitch: 0.0 };
            Player::find(player)?.move_to(&to)?;
        }
        ["refuse", name] => {
            name.clone_into(&mut this.refused.lock().unwrap());
            this.say(&format!("refuses {name}"));
        }
        ["about", name] => this.say(&about(name).unwrap_or_else(|e| format!("about {name} failed {e}"))),
        ["respawn", player, ..] => {
            let (this, given) = (this.clone(), line.splitn(3, ' ').nth(2).map(str::to_owned));
            on_player(player, move |ctx, player| {
                let them = ctx.entity(player);
                if let Some(given) = given {
                    this.timed("respawn set", || them.merge_nbt(&format!("{{respawn:{given}}}")));
                }
                let nbt = this.timed("respawn read", || them.nbt()).unwrap_or_default();
                let at = nbt.find("respawn:").map_or("none", |at| &nbt[at..(at + 160).min(nbt.len())]);
                this.say(&format!("respawn is {at}"));
                Ok(())
            })?;
        }
        ["fill", player, how] => {
            let (this, stacks) = (this.clone(), stacks(how == "rich", 0)?);
            on_player(player, move |ctx, player| {
                write(ctx, player, &stacks)?;
                this.say("filled");
                Ok(())
            })?;
        }
        ["sets", player, how, count] => {
            let (this, rich, count) = (this.clone(), how == "rich", count.parse().unwrap());
            on_player(player, move |ctx, player| change(&this, ctx, player, rich, count))?;
        }
        ["save", player] => {
            let this = this.clone();
            on_player(player, move |ctx, player| {
                this.timed("save", || raw::players::save_live(ctx, player));
                Ok(())
            })?;
        }
        ["mark", ..] => this.say(line),
        ["dump", file] => {
            let ticks = std::mem::take(&mut *this.ticks.lock().unwrap());
            std::fs::write(file, ticks).unwrap();
            info!("trial: dumped");
        }
        _ => this.say("unknown"),
    }
    Ok(())
}

struct Trial(Arc<Shared>);

impl ConcurrentPlugin for Trial {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        load.on::<event::TickStart>().handle(|this, _, e| {
            this.0.tick.store(e.tick(), Relaxed);
            let mut open = this.0.open.lock().unwrap();
            let began = Used::now();
            let gap = began.since(open.ended);
            *open = Open { began, gap, ..Open::default() };
            Ok(())
        })?;
        load.on::<event::TickEnd>().handle(|this, _, e| {
            let mut open = this.0.open.lock().unwrap();
            open.look();
            let all = Used::now().since(open.began);
            let line = format!("tick,{},{},{},{},{all},{},{}", e.tick(), micros(), e.duration() / 1000, open.first, open.gap, open.left);
            open.ended = Used::now();
            writeln!(this.0.ticks.lock().unwrap(), "{line}").unwrap();
            Ok(())
        })?;
        load.on::<event::WorldInit>().handle(|this, _, e| {
            this.0.say(&format!("event init {}", e.dimension()));
            Ok(())
        })?;
        load.on::<event::WorldLoad>().handle(|this, _, e| {
            this.0.say(&format!("event load {}", e.dimension()));
            Ok(())
        })?;
        load.on::<event::WorldUnload>().handle(|this, _, e| {
            this.0.say(&format!("event unload {}", e.dimension()));
            this.0.open.lock().unwrap().leaving.get_or_insert_with(Used::now);
            if e.dimension().strip_prefix("minecraft:") == Some(this.0.refused.lock().unwrap().as_str()) {
                e.cancel();
            }
            Ok(())
        })?;
        load.on::<event::WorldLoadFailed>().handle(|this, _, e| {
            this.0.say(&format!("event load-failed {}: {}", e.dimension(), e.reason()));
            Ok(())
        })?;
        load.on::<event::WorldUnloadFailed>().handle(|this, _, e| {
            this.0.say(&format!("event unload-failed {}: {}", e.dimension(), e.reason()));
            Ok(())
        })?;
        let line = Command::<Self, Concurrent>::argument("line", ArgType::GreedyString).executes(|this, _, given| {
            let line = given.string("line").unwrap_or_default().to_owned();
            let this = this.0.clone();
            // Where SoulWorlds would do it: on the global owner, between the ticks of the worlds.
            scheduler::run_on(Owner::Global, 0, move |_| {
                if let Err(e) = obey(&this, &line) {
                    this.say(&format!("{line} failed: {e}"));
                }
                Ok(())
            })?;
            Ok(1)
        });
        load.command(Command::literal("trial").requires_level(2).then(line))?;
        Ok(Trial(Arc::default()))
    }

    fn enable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        let this = self.0.clone();
        // Runs after the server has done what waited for the start of the tick: opening and unloading.
        scheduler::every(Owner::Global, 0, 1, move |_| {
            {
                let mut open = this.open.lock().unwrap();
                open.look();
                open.first = Used::now().since(open.began);
            }
            this.look();
            Ok(())
        })?;
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent Trial);
