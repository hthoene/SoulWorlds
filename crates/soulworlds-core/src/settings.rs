//! The settings of `config.toml`. A new one is an entry here; the file, its comments, its checks and
//! the defaults come from that.

use std::path::Path;

use soulkit::config::{self, Colors, Switch};
use soulkit::files::Problem;
use soulkit::{message_settings, settings};

/// The name of the file.
pub const FILE: &str = "config.toml";

settings! {
    /// SoulWorlds' settings. A wrong value is reported with its line, and its default stays in force.
    pub struct Settings {
        commands: Commands,
        messages: Messages,
        colors: Colors,
    }
}

settings! {
    pub struct Commands {
        /// Whether /worlds also answers to /wo. A name another plugin has already taken stays with it.
        /// Takes effect after a restart.
        short_names: bool = true => Switch,
    }
}

message_settings! {
    pub struct Messages for "SoulWorlds" {}
}

/// The settings from the plugin's folder; writes the file if there is none. Touches files.
pub fn load(folder: &Path) -> (Settings, Vec<Problem>) {
    config::load(&folder.join(FILE), FILE)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }
}
