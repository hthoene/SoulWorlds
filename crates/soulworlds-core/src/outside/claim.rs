//! Worlds another plugin looks after itself, such as plots that are worlds of their own.

use std::sync::Arc;

use crate::name::{Key, fits};

/// What a plugin says about worlds it looks after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    /// The id of the plugin.
    pub plugin: Arc<str>,
    /// Their names or keys; `*` stands for anything.
    pub worlds: Box<str>,
    /// The group whose inventories count there.
    pub group: Option<Box<str>>,
}

/// All claims, the first one counts. Cheap to clone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Claims(Arc<Vec<Claim>>);

impl Claims {
    /// The claims of a plugin are these from now on.
    pub fn set(&mut self, plugin: &str, claims: impl IntoIterator<Item = Claim>) {
        let all = Arc::make_mut(&mut self.0);
        all.retain(|claim| *claim.plugin != *plugin);
        all.extend(claims);
    }

    /// Who looks after the world with this name and key.
    pub fn of(&self, name: &str, key: &Key) -> Option<&Claim> {
        let is_meant =
            |claim: &&Claim| fits(&claim.worlds, name) || fits(&claim.worlds, key.as_str());
        self.0.iter().find(is_meant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_replaces_only_its_own_claims() {
        let claim = |plugin: &str, worlds: &str| Claim {
            plugin: plugin.into(),
            worlds: worlds.into(),
            group: None,
        };
        let mut claims = Claims::default();
        claims.set("plots", [claim("plots", "plot_*"), claim("plots", "sky:*")]);
        claims.set("arena", [claim("arena", "*_7")]);
        let whose = |claims: &Claims, key: &str| {
            let key = Key::parse(key).unwrap();
            claims
                .of(key.short(), &key)
                .map(|one| one.plugin.to_string())
        };
        assert_eq!(whose(&claims, "plot_7").as_deref(), Some("plots"));
        assert_eq!(whose(&claims, "sky:a").as_deref(), Some("plots"));
        assert_eq!(whose(&claims, "a"), None);
        claims.set("plots", []);
        assert_eq!(whose(&claims, "plot_7").as_deref(), Some("arena"));
        assert_eq!(whose(&claims, "sky:a"), None);
    }
}
