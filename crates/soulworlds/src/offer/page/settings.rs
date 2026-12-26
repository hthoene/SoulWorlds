//! `config.toml` as a page. A change counts at once, as after `/worlds reload`. Who may make one is up
//! to the panel, by the mark of each setting.

use std::fmt;
use std::sync::Arc;

use soulkit::config::Current;
use soulkit::files::Problem;
use soulkit_server::panel;
use soulworlds_core::settings::Settings;

use crate::works::Works;

/// What the page is called, for ever.
pub const PAGE: &str = "settings";

/// Sections that belong together, with their titles.
type Group = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

const GROUPS: [Group; 6] = [
    (
        "general",
        "SoulWorlds",
        &[
            ("parts", "Parts that are on"),
            ("commands", "Names of the commands"),
            ("command", "How commands are read"),
        ],
    ),
    (
        "worlds",
        "Worlds",
        &[
            ("world", "Making and loading"),
            ("deleted-worlds", "Deleted worlds"),
            ("files", "Work on folders"),
            ("limits", "How much at a time"),
        ],
    ),
    (
        "ways",
        "Ways between worlds",
        &[
            ("spawn", "Joining and dying"),
            ("teleport", "Teleports"),
            ("netherportals", "Nether and End portals"),
            (
                "netherportals.portal-auto-link-when.nether",
                "Names of Nether worlds",
            ),
            (
                "netherportals.portal-auto-link-when.end",
                "Names of End worlds",
            ),
            ("netherportals.portal", "Looking for a portal"),
        ],
    ),
    (
        "portals",
        "Portals",
        &[
            ("portals.portal-creation", "Making them"),
            ("portals.portal-usage", "Going through"),
        ],
    ),
    (
        "inventories",
        "Inventories",
        &[
            ("inventories.share-handling", "What belongs to whom"),
            ("inventories.sharables", "What can be shared"),
        ],
    ),
    (
        "looks",
        "Messages and other plugins",
        &[
            ("messages", "Messages"),
            ("colors", "Colours"),
            ("api", "Other plugins"),
            ("misc", "Other"),
        ],
    ),
];

type Check = dyn Fn() -> Vec<Problem> + Send + Sync;

/// The settings, and what has to be done before and after a change.
#[derive(Clone)]
pub struct Rules {
    pub current: Arc<Current<Settings>>,
    /// Before one is written.
    keep: Arc<Check>,
    /// Lets them count.
    follow: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for Rules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rules").finish_non_exhaustive()
    }
}

impl Rules {
    pub fn new(works: &Works) -> Self {
        let worlds = works.worlds();
        let (kept, followed) = (worlds.clone(), works.clone());
        Self::of(
            worlds.settings(),
            move || kept.keep_settings(),
            move || followed.follow_settings(),
        )
    }

    pub fn of(
        current: &Arc<Current<Settings>>,
        keep: impl Fn() -> Vec<Problem> + Send + Sync + 'static,
        follow: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            current: Arc::clone(current),
            keep: Arc::new(keep),
            follow: Arc::new(follow),
        }
    }

    pub fn follow(&self) {
        (self.follow)();
    }
}

/// The page, for a panel.
pub fn page(rules: &Rules) -> panel::Settings<Settings> {
    let keep = Arc::clone(&rules.keep);
    let page = panel::Settings::new(PAGE, "Settings", &rules.current).check(move |_| keep());
    GROUPS.iter().fold(page, |page, (id, title, sections)| {
        page.group(id, title, sections.iter().copied())
    })
}
