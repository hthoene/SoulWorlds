//! Work on worlds, which takes longer than a call.

use std::collections::BTreeMap;

use soulkit_api::orders::new_id;
use soulkit_api::sdk::{Ctx, Result as SdkResult, Uuid};
use soulkit_api::{Event, Fault, Function, Orders, Outcome, Taken, record, words};

use crate::SOULWORLDS;

words! {
    /// What to do with a world.
    pub enum Deed {
        /// Makes a new one.
        Create = "create",
        /// Opens one that is known.
        Load = "load",
        /// Closes it. It stays known.
        Unload = "unload",
        /// SoulWorlds forgets it, and its folder stays.
        Remove = "remove",
        /// Makes a copy with the name `to`.
        Clone = "clone",
        /// Makes it anew. What it was is kept for a while.
        Regenerate = "regenerate",
        /// Deletes it. It is kept for a while.
        Delete = "delete",
        /// Brings the kept world `kept` back.
        Restore = "restore",
        /// Deletes the kept world `kept` for good.
        Purge = "purge",
    }
}

words! {
    /// What a copy or a world with new ground does not take over.
    pub enum Reset {
        /// The properties.
        Config = "config",
        /// The rules of the game.
        GameRules = "gamerules",
        /// The world border.
        Border = "border",
    }
}

record! {
    /// Work on a world. [`Work::create`] and the others make one.
    #[non_exhaustive]
    pub struct Work {
        /// The id of the order: a random UUID the caller makes up. The same one again does nothing.
        id: Uuid,
        /// What to do.
        work: Deed,
        /// The name or id of the world; with `create` the name of the new one. Not with `restore` and
        /// `purge`.
        world: Option<String>,
        /// With `clone`: the name of the copy. With `restore`: another name than it had.
        to: Option<String>,
        /// With `restore` and `purge`: the number of the kept world.
        kept: Option<u64>,
        /// With `restore`: whether it takes the place of the world that has its name now, which is kept
        /// instead.
        exchange: bool = false,
        /// With `create`: `normal`, `nether` or `the_end`.
        environment: String = "normal".to_owned(),
        /// With `create`: what makes the ground, as `/worlds create --generator` takes it.
        generator: Option<String>,
        /// With `create` and `regenerate`: the seed. Missing: a random one, or with `regenerate` the same
        /// as before.
        seed: Option<String>,
        /// With `regenerate`: another seed than before that is drawn.
        new_seed: bool = false,
        /// With `create`: whether there are villages, temples and the like.
        structures: bool = true,
        /// With `create`: values of its properties, as players type them.
        properties: BTreeMap<String, String> = BTreeMap::new(),
        /// With `clone` and `regenerate`: what is not taken over.
        reset: Vec<Reset> = Vec::new(),
        /// Whether players who are there go to the main world first. Without it the work is refused
        /// while somebody is there. `clone` needs it only on a server that cannot copy a loaded world,
        /// since a plugin stores the chunks or the players.
        send_away: bool = false,
        /// With `delete`: for good, without keeping it.
        now: bool = false,
    }
}

impl Work {
    fn of(work: Deed) -> Self {
        Self {
            id: new_id(),
            work,
            world: None,
            to: None,
            kept: None,
            exchange: false,
            environment: "normal".to_owned(),
            generator: None,
            seed: None,
            new_seed: false,
            structures: true,
            properties: BTreeMap::new(),
            reset: Vec::new(),
            send_away: false,
            now: false,
        }
    }

    fn on(work: Deed, world: impl Into<String>) -> Self {
        let world = Some(world.into());
        Self {
            world,
            ..Self::of(work)
        }
    }

    /// Makes a normal world with a random seed.
    pub fn create(name: impl Into<String>) -> Self {
        Self::on(Deed::Create, name)
    }

    /// Opens a world.
    pub fn load(world: impl Into<String>) -> Self {
        Self::on(Deed::Load, world)
    }

    /// Closes a world.
    pub fn unload(world: impl Into<String>) -> Self {
        Self::on(Deed::Unload, world)
    }

    /// Lets SoulWorlds forget a world.
    pub fn remove(world: impl Into<String>) -> Self {
        Self::on(Deed::Remove, world)
    }

    /// Copies a world.
    pub fn copy(world: impl Into<String>, to: impl Into<String>) -> Self {
        let to = Some(to.into());
        Self {
            to,
            ..Self::on(Deed::Clone, world)
        }
    }

    /// Makes a world anew with the same seed.
    pub fn regenerate(world: impl Into<String>) -> Self {
        Self::on(Deed::Regenerate, world)
    }

    /// Deletes a world.
    pub fn delete(world: impl Into<String>) -> Self {
        Self::on(Deed::Delete, world)
    }

    /// Brings a kept world back.
    pub fn restore(kept: u64) -> Self {
        let kept = Some(kept);
        Self {
            kept,
            ..Self::of(Deed::Restore)
        }
    }

    /// Deletes a kept world for good.
    pub fn purge(kept: u64) -> Self {
        let kept = Some(kept);
        Self {
            kept,
            ..Self::of(Deed::Purge)
        }
    }

    /// With `nether` or `the_end`: another kind of world.
    #[must_use]
    pub fn environment(self, environment: impl Into<String>) -> Self {
        let environment = environment.into();
        Self {
            environment,
            ..self
        }
    }

    /// What makes the ground of a new world.
    #[must_use]
    pub fn generator(self, generator: impl Into<String>) -> Self {
        let generator = Some(generator.into());
        Self { generator, ..self }
    }

    /// With this seed.
    #[must_use]
    pub fn seed(self, seed: impl Into<String>) -> Self {
        let seed = Some(seed.into());
        Self { seed, ..self }
    }

    /// A new world has this value of a property.
    #[must_use]
    pub fn with(mut self, property: impl Into<String>, value: impl Into<String>) -> Self {
        self.properties.insert(property.into(), value.into());
        self
    }

    /// Players who are there go to the main world first.
    #[must_use]
    pub fn sending_away(self) -> Self {
        Self {
            send_away: true,
            ..self
        }
    }

    /// Orders it and answers its id. `end` runs once, when it is over; for that [`WORKS`] has to
    /// listen. After an error it does not run.
    ///
    /// If the error [is unclear](Fault::is_unclear), start the same work again: it is not carried out
    /// twice. With [`Outcome::Lost`] SoulWorlds was switched off, and [`progress`] tells by the id what
    /// has become of it once it is back.
    pub fn start(
        &self,
        ctx: &Ctx<'_>,
        end: impl FnOnce(&Ctx<'_>, Outcome<Done>) -> SdkResult<()> + Send + 'static,
    ) -> Result<Uuid, Fault> {
        WORKS.start(ctx, &WORK, self.id, self.clone(), end)?;
        Ok(self.id)
    }
}

words! {
    /// How an order has ended.
    pub enum End {
        /// As asked.
        Done = "done",
        /// The world is there and known, but could not be opened, as `text` says.
        Unopened = "unopened",
        /// It has come to nothing, as `text` says.
        Failed = "failed",
    }
}

record! {
    /// An order is over.
    #[non_exhaustive]
    pub struct Done {
        /// Its id.
        id: Uuid,
        /// The plugin that gave it.
        plugin: String,
        /// How it has ended.
        end: End,
        /// What went wrong, one sentence for a log.
        text: Option<String>,
        /// What it was about.
        work: Deed,
        /// The name of the world, or `#3` for the kept one with this number.
        world: String,
    }
}

impl Done {
    /// The end of the order `id` of `plugin`, this `work` on this `world`.
    pub fn new(
        (id, plugin): (Uuid, String),
        (work, world): (Deed, String),
        end: End,
        text: Option<String>,
    ) -> Self {
        Self {
            id,
            plugin,
            end,
            text,
            work,
            world,
        }
    }

    /// Whether everything is as it should be.
    pub fn is_done(&self) -> bool {
        self.end == End::Done
    }
}

words! {
    /// How far an order is.
    pub enum State {
        /// It has not begun. Others may be before it.
        Waiting = "waiting",
        /// It is under way.
        Running = "running",
        /// It is over.
        Ended = "ended",
    }
}

record! {
    /// How far an order is.
    #[non_exhaustive]
    pub struct Progress {
        /// Whether it waits, runs or is over.
        state: State,
        /// Once it is over: how it ended, as the event says it.
        end: Option<Done>,
    }
}

impl Progress {
    /// An order that is in this state.
    pub const fn new(state: State) -> Self {
        Self { state, end: None }
    }

    /// One that is over.
    pub const fn ended(end: Done) -> Self {
        let state = State::Ended;
        Self {
            state,
            end: Some(end),
        }
    }
}

record! {
    /// Which order is meant.
    pub struct Order {
        /// Its id.
        id: Uuid,
    }
}

/// How far an order of this plugin is, also one from before the server was started anew.
pub fn progress(ctx: &Ctx<'_>, id: Uuid) -> Result<Progress, Fault> {
    SOULWORLDS.call(ctx, &PROGRESS, Order { id })
}

/// Orders work; [`Work::start`] calls it.
pub const WORK: Function<Work, Taken<Done>> = Function::change(
    "world.work",
    "Orders work on a world: what `/worlds create`, `load`, `unload`, `remove`, `clone`, `regen`, \
     `delete`, `restore` and `purge-deleted` do, with the same checks, but without a question: whoever \
     calls has asked. The call answers at once, and the event `soulworlds:done` tells the end, also why \
     nothing could be done. Creating, making anew, deleting and restoring go on after the start if the \
     server has stopped or crashed meanwhile, and a copy that was cut off has failed. Loading, unloading \
     and `purge` are not gone on with: order them again.",
);

/// How far an order is; [`progress`] calls it.
pub const PROGRESS: Function<Order, Progress> = Function::restricted(
    "work.get",
    "How far an order of the calling plugin is, or how it ended. The last 1,024 that are over are \
     remembered for each plugin, also when the server is started anew. `not-found` for all others: after \
     a crash that means it had not begun.",
);

/// An order is over.
pub const ENDED: Event<Done> = Event::new(
    "soulworlds:done",
    "An order of a plugin is over, and that is on the disk: the same id begins nothing any more. Work \
     players have typed does not appear here; `soulworlds:world` tells of all work.",
);

/// The orders of this plugin. `WORKS.listen(load)?` in `load` hears their ends.
pub static WORKS: Orders<Done> = Orders::new(&SOULWORLDS, ENDED, |done| done.id);
