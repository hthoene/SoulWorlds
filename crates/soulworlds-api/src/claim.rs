//! Worlds a plugin looks after itself.

use soulkit_api::extension::{Description, extend};
use soulkit_api::sdk::{Load, Result as SdkResult};
use soulkit_api::{Threading, record};

/// The version of [`Adds`].
pub const ADDS_VERSION: (u32, u32) = (1, 0);

record! {
    /// Worlds a plugin looks after itself.
    pub struct Claim {
        /// Their name or id; `*` stands for anything: `plot_*`. At most 64 letters.
        worlds: String,
        /// The group of SoulWorlds whose inventories count there. Missing: as the operator has set it for
        /// these worlds.
        group: Option<String>,
    }
}

// The record needs it to know when there is nothing to send.
impl PartialEq for Claim {
    fn eq(&self, other: &Self) -> bool {
        self.worlds == other.worlds && self.group == other.group
    }
}

impl Claim {
    /// The worlds whose name or id is this one, where `*` stands for anything.
    pub fn new(worlds: impl Into<String>) -> Self {
        let worlds = worlds.into();
        Self {
            worlds,
            group: None,
        }
    }

    /// The inventories of this group count there.
    #[must_use]
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }
}

record! {
    /// What a plugin adds to SoulWorlds.
    #[non_exhaustive]
    pub struct Adds {
        /// Worlds it looks after itself, at most 256.
        worlds: Vec<Claim> = Vec::new(),
    }
}

impl Description for Adds {
    fn names(&self) -> Vec<&str> {
        let worlds = self.worlds.iter();
        worlds.map(|claim| claim.worlds.as_str()).collect()
    }
}

/// Says that the plugin with this id, which is the one that calls, looks after these worlds itself.
/// In `load`; works without SoulWorlds as well, and whichever of the two starts first.
pub fn claim_worlds<P: Send + 'static, M: Threading<P>>(
    load: &mut Load<P, M>,
    plugin: &str,
    worlds: impl IntoIterator<Item = Claim>,
) -> SdkResult<()> {
    let worlds = worlds.into_iter().collect();
    extend(load, plugin, "soulworlds", ADDS_VERSION, Adds { worlds }).register()?;
    Ok(())
}
