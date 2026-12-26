//! Every `config.yml`. Most settings have the same name, so each finds its value by itself, also one
//! that comes with a later version; the tables here say the rest.

use std::collections::BTreeSet;

use soulkit::files::Problem;
use soulkit::foreign::{Names, Value, values, with};
use soulkit::message::Message;

use super::old::{Old, own};
use crate::group::Share;
use crate::settings::{FILE, Settings};

/// The names of worlds are compared in one place.
const NAMES: &str = "moving.setting.names";
/// Between plugins of the other server.
const ORDER: &str = "moving.setting.order";
/// Of that server.
const PAPER: &str = "moving.setting.paper";
/// Nothing to choose here.
const ALWAYS: &str = "moving.setting.always";
/// How it stores things.
const STORING: &str = "moving.setting.storing";
/// One setting for those of all parts.
const PLACEHOLDERS: &str = "moving.setting.placeholders";
/// It may come.
const LATER: &str = "moving.setting.later";

// Written in two parts where an area of our texts is called the same, or a test would look for a text.
const CORE: Names = Names {
    renamed: &[
        (
            concat!("portal", ".use-custom-portal-search"),
            "netherportals.portal.use-custom-portal-search",
        ),
        (
            concat!("portal", ".custom-portal-search-radius"),
            "netherportals.portal.custom-portal-search-radius",
        ),
        ("messaging.register-papi-hook", "api.placeholders"),
        ("messaging.default-locale", "messages.default-language"),
    ],
    others: &[
        (
            concat!("world", ".world-name-format.nether"),
            "%overworld%_nether",
            NAMES,
        ),
        (
            concat!("world", ".world-name-format.end"),
            "%overworld%_the_end",
            NAMES,
        ),
        (concat!("world", ".warn-alias-conflicts"), "true", ALWAYS),
        ("messaging.enable-chat-prefix", "false", LATER),
        ("messaging.chat-prefix-format", "[%world%]%chat%", LATER),
        ("messaging.warn-invalid-papi-format", "true", LATER),
        (
            "messaging.invalid-papi-format-returns-blank",
            "false",
            LATER,
        ),
        ("messaging.per-player-locale", "true", ALWAYS),
        ("command.show-legacy-aliases", "false", ALWAYS),
        ("event-priority.player-portal", "high", ORDER),
        ("event-priority.player-respawn", "low", ORDER),
        ("event-priority.player-spawn-location", "normal", ORDER),
        ("event-priority.player-teleport", "highest", ORDER),
        ("event-priority.player-changed-world", "normal", ORDER),
        ("misc.bukkit-yml-path", "bukkit.yml", PAPER),
        ("misc.server-properties-path", "server.properties", PAPER),
        (
            "misc.paper-global-config-path",
            "config/paper-global.yml",
            PAPER,
        ),
        ("misc.auto-detect-generator-plugins", "true", PAPER),
        ("misc.debug-permissions", "false", LATER),
        ("misc.silent-start", "false", ALWAYS),
        ("misc.show-donation-message", "true", ALWAYS),
    ],
    defaults: &[("messages.default-language", "en")],
    silent: &["version"],
    only_main: &[],
};

const PORTALS: Names = Names {
    renamed: &[],
    others: &[("portal-usage.use-on-move", "true", ALWAYS)],
    defaults: &[],
    silent: &["version"],
    only_main: &[],
};

const LINKS: Names = Names {
    renamed: &[],
    others: &[],
    defaults: &[],
    silent: &["version"],
    only_main: &[],
};

const INVENTORIES: Names = Names {
    renamed: &[],
    others: &[
        (
            "sharables.validate-bed-anchor-respawn-location",
            "true",
            ALWAYS,
        ),
        (
            "sharables.use-improved-respawn-location-detection",
            "true",
            ALWAYS,
        ),
        ("misc.register-papi-hook", "true", PLACEHOLDERS),
        ("misc.max-items-size.inventory", "36", ALWAYS),
        ("misc.max-items-size.ender-chest", "27", ALWAYS),
        ("misc.max-items-size.armor", "4", ALWAYS),
        ("performance.apply-playerdata-on-join", "false", STORING),
        ("performance.preload-data-on-join.worlds", "[]", STORING),
        ("performance.preload-data-on-join.groups", "[]", STORING),
    ],
    defaults: &[],
    // How it writes and keeps things in memory says nothing about what players have.
    silent: &[
        "version",
        "first-run",
        "performance",
        "sharables.use-byte-serialization-for-inventory-data",
    ],
    only_main: &[],
};

/// The list of shares that have to be switched on.
const OPTIONAL: &str = "active-optional-shares";

impl Old {
    /// What somebody has set here already stays, and is told.
    pub(super) fn options(&self, now: &Settings, lost: &mut Vec<Problem>) -> Settings {
        let mut wanted = self.core.over(now, &CORE, lost);
        let options = &self.portal_options;
        wanted.portals = options.over(&wanted.portals, &PORTALS, lost);
        let options = &self.link_options;
        wanted.netherportals = options.over(&wanted.netherportals, &LINKS, lost);
        self.inventory_settings(&mut wanted, lost);
        keep_own(now, &wanted, lost)
    }

    fn inventory_settings(&self, wanted: &mut Settings, lost: &mut Vec<Problem>) {
        let options = &self.inventory_options;
        let set = &mut wanted.inventories;
        *set = options
            .clone()
            .without(&["share-handling"])
            .over(set, &INVENTORIES, lost);
        let sharing = options.part("share-handling");
        let list = sharing.entries().iter().find(|one| one.key == OPTIONAL);
        let rest = sharing.clone().without(&[OPTIONAL]);
        set.share_handling = rest.over(&set.share_handling, &LINKS, lost);
        let Some(one) = list else {
            return;
        };
        let Value::List(names) = &one.value else {
            return;
        };
        let mut active = BTreeSet::new();
        for name in names.iter().filter_map(Value::text) {
            match Share::named(name).filter(|share| share.is_optional()) {
                Some(share) if active.insert(share.name()) => {
                    let own = &mut set.share_handling.active_optional_shares;
                    if !own.contains(&share) {
                        own.push(share);
                    }
                }
                Some(_) => {}
                None => {
                    let what = Message::new("moving.import.share").arg(name);
                    lost.push(sharing.problem(OPTIONAL, one.line, what));
                }
            }
        }
    }

    /// Whether each game mode had inventories of its own.
    pub fn has_modes(&self) -> bool {
        let name = ["share-handling", "enable-gamemode-share-handling"];
        let value = self.inventory_options.get(&name);
        value.and_then(Value::is_on).unwrap_or(false)
    }
}

/// The wanted settings, except where somebody has set something else than the default already.
fn keep_own(now: &Settings, wanted: &Settings, lost: &mut Vec<Problem>) -> Settings {
    let (here, usual) = (values(now), values(&Settings::default()));
    let mut kept = wanted.clone();
    for (key, value) in values(wanted) {
        let there = here.get(&key);
        let there = there.filter(|there| **there != value && Some(*there) != usual.get(&key));
        let Some(there) = there else { continue };
        // It was read from a file like this.
        kept = with(&kept, &key, there).unwrap_or(kept);
        lost.push(Problem {
            key,
            ..Problem::of(FILE, own().arg(value))
        });
    }
    kept
}

/// Each setting that is not as before, as it stands in the file.
pub fn changed(before: &Settings, after: &Settings) -> Vec<String> {
    let (before, after) = (values(before), values(after));
    let differs = |(key, value): &(String, String)| before.get(key) != Some(value);
    let new = after.into_iter().filter(differs);
    new.map(|(key, value)| format!("{key} = {value}")).collect()
}
