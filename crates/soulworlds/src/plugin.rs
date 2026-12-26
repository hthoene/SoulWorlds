//! The plugin's life: what it registers and starts.

use std::sync::Arc;

use soulkit::command::spec::Familiar;
use soulkit_server::api::Extensions;
use soulkit_server::normal::Normal;
use soulkit_server::sdk::abi::commands::permission_default;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir, raw, scheduler};
use soulkit_server::{Kit, Wake};
use soulworlds_api::Adds;
use soulworlds_commands::foreign::Through;
use soulworlds_commands::{NODES, Seen, commands};
use soulworlds_core::group;

use crate::keep::Keeper;
use crate::moving::{self, Moves, Waits};
use crate::offer::{self, Others, Outside};
use crate::players::{Carried, Lasts, Players, notice};
use crate::portals::Gates;
use crate::rest::Rests;
use crate::server::Around;
use crate::spawns::Spawns;
use crate::travel::Journeys;
use crate::works::Works;
use crate::worlds::{Typed, Worlds};
use crate::{handler, opened};

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulWorlds {
    pub(crate) worlds: Worlds,
    pub(crate) works: Works,
    pub(crate) rests: Rests,
    pub(crate) journeys: Journeys,
    pub(crate) keeper: Keeper,
    pub(crate) gates: Gates,
    pub(crate) spawns: Spawns,
    pub(crate) players: Players,
    pub(crate) moves: Moves,
    /// Worlds other plugins look after themselves.
    pub(crate) claims: Extensions<Adds>,
}

impl ConcurrentPlugin for SoulWorlds {
    /// Only so can worlds be opened before the first player joins.
    const EXCLUSIVE_LIFECYCLE: bool = true;

    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let mut wake = Wake::default();
        opened::register(load)?;
        handler::register(load, &mut wake)?;
        let folder = data_dir()?;
        let own = folder.clone();
        let is_first = !folder.join(group::FILE).exists();
        let (worlds, problems) = Worlds::open(folder.clone(), wake, Others::new()?);
        let settings = Arc::clone(&worlds.view().settings);
        let short_names = if settings.commands.short_names {
            Familiar::With
        } else {
            Familiar::Without
        };
        let works = Works::new(worlds.clone());
        let rests = Rests::new(&works);
        let keeper = Keeper::new(worlds.clone(), Normal::new(load)?);
        let spawns = Spawns::default();
        let lasts = Lasts::default();
        let journeys = Journeys::new(worlds.clone(), spawns.clone(), rests.clone(), lasts.clone());
        let players = Players::new(
            (worlds.clone(), &folder),
            spawns.clone(),
            rests.clone(),
            lasts,
        );
        let waits = Waits::open(worlds.clone(), spawns.clone(), &own.join(moving::FOLDER));
        let moves = Moves::new(works.clone(), players.clone(), waits, own);
        let doing = Arc::new(Around {
            works: works.clone(),
            keeper: keeper.clone(),
            moves: moves.clone(),
        });
        let carried = Arc::new(Carried::new(players.clone(), works.clone()));
        let known = worlds.clone();
        let travel = Arc::new(journeys.clone());
        let gates = Gates::new(load, worlds.clone(), journeys.clone())?;
        let portals = Arc::new(gates.clone());
        let seen = move || Seen {
            view: known.view(),
            files: Arc::clone(&carried) as _,
            server: Arc::clone(&doing) as _,
            travel: Arc::clone(&travel) as _,
            portals: Arc::clone(&portals) as _,
            inventories: Arc::clone(&carried) as _,
            through: Through::default(),
            line: None,
        };
        let outside = Outside::new(&worlds, seen.clone());
        let commands = commands(&settings.parts);
        let answering = worlds.clone();
        let kit = Kit::by_source(
            "soulworlds",
            commands,
            move |source| Seen {
                line: Some(Arc::new(Typed {
                    source: source.clone(),
                    worlds: answering.clone(),
                })),
                ..seen()
            },
            |effect, _| match effect {},
        );
        let kit = kit
            .asks(worlds.others().question())
            .familiar(short_names)
            .also("worlds", settings.commands.extra_names.clone());
        worlds.speak_with(kit.texts());
        kit.log(&problems);
        if is_first {
            notice::first(&worlds);
        }
        kit.load(load)?;
        journeys.load(load)?;
        keeper.load();
        for node in NODES {
            raw::commands::register_permission(node, permission_default::OP)?;
        }
        let claims = offer::register(load, &outside, &works)?;
        #[cfg(feature = "trial")]
        crate::trial::register(load)?;
        Ok(Self {
            worlds,
            works,
            rests,
            journeys,
            keeper,
            gates,
            spawns,
            players,
            moves,
            claims,
        })
    }

    fn enable(&self, ctx: &Ctx<'_>) -> Result<()> {
        self.journeys.enable()?;
        self.keeper.look_at_server();
        notice::others(&self.worlds);
        notice::conflicts(&self.worlds);
        // Before the worlds of others are taken in or loaded.
        self.claims.look(ctx);
        self.works.start(ctx)?;
        if self.worlds.read().has_inventories {
            self.players.go_on_changing();
            let players = self.players.clone();
            scheduler::run_async(move || players.go_on())?;
        }
        for world in World::all()? {
            self.spawns.opened(ctx, world);
            self.moves.waits().opened(ctx, world);
        }
        self.moves.resume();
        Ok(())
    }

    fn disable(&self, ctx: &Ctx<'_>) -> Result<()> {
        self.worlds.finish(ctx);
        self.works.orders().finish(ctx);
        Ok(())
    }
}
