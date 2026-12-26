//! `/worlds portals config`: the settings of portals.

use soulkit::arguments;
use soulkit::command::kind::Words;
use soulkit::command::{Optional, Required};
use soulworlds_core::settings::Setting;

use crate::admin::{SettingOf, configure};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        setting: Setting = Required(SettingOf("portals.")),
        value: Option<String> = Optional(Words),
    }
}

pub const COMMAND: Command = Command::new(
    &["portals config", "p config"],
    "soulworlds.portal.config",
    |given, _| {
        let Input { setting, value } = Input::read(given)?;
        Ok(configure(setting, value))
    },
)
.within(&WORLDS)
.text("portal.config")
.takes(Input::PARAMS);
