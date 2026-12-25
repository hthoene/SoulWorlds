//! The plugin's life: what it registers and starts.

use std::sync::Arc;

use soulkit::command::spec::Familiar;
use soulkit_server::sdk::abi::commands::permission_default;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir, raw};
use soulkit_server::{Kit, Wake};
use soulworlds_commands::{COMMANDS, NODES, Seen};

use crate::handler;
use crate::travel::Journeys;
use crate::worlds::Worlds;

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulWorlds {
    pub(crate) worlds: Worlds,
    pub(crate) journeys: Journeys,
}

impl ConcurrentPlugin for SoulWorlds {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let mut wake = Wake::default();
        handler::register(load, &mut wake)?;
        let (worlds, problems) = Worlds::open(data_dir()?, wake);
        let settings = Arc::clone(&worlds.view().settings);
        let short_names = if settings.commands.short_names {
            Familiar::With
        } else {
            Familiar::Without
        };
        let files = Arc::new(worlds.clone());
        let journeys = Journeys::new(worlds.clone());
        let travel = Arc::new(journeys.clone());
        let seen = move |_| Seen {
            view: files.view(),
            files: Arc::clone(&files) as _,
            server: Arc::clone(&files) as _,
            travel: Arc::clone(&travel) as _,
        };
        let kit = Kit::with("soulworlds", COMMANDS, seen, |effect, _| match effect {});
        let kit = kit
            .familiar(short_names)
            .also("worlds", settings.commands.extra_names.clone());
        worlds.speak_with(kit.texts());
        kit.log(&problems);
        kit.load(load)?;
        journeys.load(load)?;
        for node in NODES {
            raw::commands::register_permission(node, permission_default::OP)?;
        }
        Ok(Self { worlds, journeys })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.journeys.enable()
    }

    fn disable(&self, _: &Ctx<'_>) -> Result<()> {
        self.worlds.finish();
        Ok(())
    }
}
