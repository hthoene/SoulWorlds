//! The plugin's life: what it registers and starts.

use soulkit::command::spec::Familiar;
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulworlds_commands::COMMANDS;
use soulworlds_core::settings;

use crate::handler;

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulWorlds;

impl ConcurrentPlugin for SoulWorlds {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let (settings, problems) = settings::load(&data_dir()?);
        let short_names = if settings.commands.short_names {
            Familiar::With
        } else {
            Familiar::Without
        };
        let kit = Kit::with("soulworlds", COMMANDS, |_| (), |effect, _| match effect {});
        let kit = kit.familiar(short_names);
        kit.texts().use_palette(settings.colors.palette());
        kit.texts().use_name(&settings.messages.prefix);
        kit.log(&problems);
        kit.load(load)?;
        handler::register(load)?;
        Ok(Self)
    }
}
