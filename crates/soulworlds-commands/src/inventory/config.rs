//! `/worlds inventories config`: the settings of inventories.

use soulkit::arguments;
use soulkit::command::kind::Words;
use soulkit::command::{Optional, Required};
use soulworlds_core::settings::Setting;

use crate::admin::{SettingOf, configure};
use crate::{Command, SoulWorlds, WORLDS};

arguments! {
    struct Input for SoulWorlds {
        setting: Setting = Required(SettingOf("inventories.")),
        value: Option<String> = Optional(Words),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories config", "inv config"],
    "soulworlds.inventories.config",
    |given, _| {
        let Input { setting, value } = Input::read(given)?;
        Ok(configure(setting, value))
    },
)
.within(&WORLDS)
.text("inventory.config")
.takes(Input::PARAMS);
