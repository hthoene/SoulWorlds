//! The plugin's life: what it registers and starts.

use std::sync::Arc;

use soulkit::command::spec::Familiar;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulkit_server::{Kit, Wake};
use soulworlds_commands::{COMMANDS, Seen};

use crate::handler;
use crate::worlds::Worlds;

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulWorlds {
    pub(crate) worlds: Worlds,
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
        let seen = move |_| Seen {
            view: files.view(),
            files: Arc::clone(&files) as _,
            server: Arc::clone(&files) as _,
        };
        let kit = Kit::with("soulworlds", COMMANDS, seen, |effect, _| match effect {});
        let kit = kit
            .familiar(short_names)
            .also("worlds", settings.commands.extra_names.clone());
        worlds.speak_with(kit.texts());
        kit.log(&problems);
        kit.load(load)?;
        Ok(Self { worlds })
    }

    fn disable(&self, _: &Ctx<'_>) -> Result<()> {
        self.worlds.finish();
        Ok(())
    }
}
