//! The server around a call of another plugin or a page, as commands see it.

use std::fmt;
use std::sync::Arc;

use soulkit::command::Caller;
use soulkit::command::caller::{About, OnlinePlayer, Sender, View, WorldName};
use soulkit::command::players::{KnownPlayer, NoPlayer};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit_api::{Reason, Refused};
use soulkit_server::sdk::{Ctx, Error, error};
use soulkit_server::{trouble, who, worlds};
use soulworlds_commands::foreign::{Behalf, Stopped};
use soulworlds_commands::{Seen, SoulWorlds as Commands};

use crate::travel::may;
use crate::worlds::Worlds;

/// What calls from outside need of the plugin. Clones share it.
#[derive(Clone)]
pub struct Outside {
    seen: Arc<dyn Fn() -> Seen + Send + Sync>,
    worlds: Worlds,
}

impl fmt::Debug for Outside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outside").finish_non_exhaustive()
    }
}

/// One call, or a part of one.
pub struct Call<'a> {
    ctx: Option<&'a Ctx<'a>>,
    own: Seen,
    worlds: &'a Worlds,
}

impl Outside {
    /// `seen`: what commands see at this moment.
    pub fn new(worlds: &Worlds, seen: impl Fn() -> Seen + Send + Sync + 'static) -> Self {
        Self {
            seen: Arc::new(seen),
            worlds: worlds.clone(),
        }
    }

    pub const fn worlds(&self) -> &Worlds {
        &self.worlds
    }

    /// The server now, with the context of the call if this is its thread.
    pub fn call<'a>(&'a self, ctx: Option<&'a Ctx<'a>>) -> Call<'a> {
        Call {
            ctx,
            own: (self.seen)(),
            worlds: &self.worlds,
        }
    }

    /// A message as English text.
    pub fn text(&self, message: &Message) -> String {
        let texts = self.worlds.texts();
        texts.map_or_else(|| format!("{message:?}"), |texts| texts.plain(message))
    }

    /// A message for whoever a page is answered.
    pub fn for_panel(&self, message: &Message) -> String {
        let texts = self.worlds.texts();
        texts.map_or_else(String::new, |texts| texts.for_panel(message))
    }

    /// Why a line has done nothing, for the plugin that calls.
    pub fn refused(&self, why: &Stopped) -> Refused {
        let (reason, why) = match why {
            Stopped::NotAllowed(why) => (Reason::NotAllowed, why),
            Stopped::Refused(why) | Stopped::Ask(why) => (Reason::Invalid, why),
        };
        Refused::new(reason, self.text(why))
    }
}

impl<'a> Call<'a> {
    /// The plugin itself, which may everything the console may.
    pub fn plugin(&'a self, plugin: &'a str) -> Behalf<'a> {
        Behalf::new(self, &may, plugin, None)
    }
}

impl Caller<Commands> for Call<'_> {
    fn sender(&self) -> Sender {
        Sender::Console
    }

    fn may(&self, _: &str) -> bool {
        true
    }

    fn position(&self) -> Option<BlockPos> {
        None
    }

    fn view(&self) -> Option<View> {
        None
    }

    fn world(&self) -> Option<String> {
        None
    }

    fn worlds(&self) -> Vec<WorldName> {
        worlds::all()
    }

    fn players(&self) -> Vec<OnlinePlayer> {
        who::online()
    }

    fn player(&self, name: &str) -> Option<OnlinePlayer> {
        who::find(name)
    }

    fn find_player(&self, name: &str) -> Result<KnownPlayer, NoPlayer> {
        who::known(name)
    }

    fn player_name(&self, id: u128) -> Option<String> {
        who::name(id)
    }

    fn own(&self) -> &Seen {
        &self.own
    }

    fn about(&self) -> About {
        who::about("soulworlds")
    }

    fn reload_texts(&self) -> Vec<Problem> {
        Vec::new()
    }

    fn is_refused(&self, _: &str, data: &[u8]) -> bool {
        // The only event commands ask with.
        let ask = self.worlds.others().question();
        let lines = str::from_utf8(data).map_err(|error| Error::msg(error.to_string()));
        let refused = lines.and_then(|lines| ask.ask(self.ctx, lines));
        refused.unwrap_or_else(|problem| {
            trouble::note("asking other plugins", &problem);
            error!(
                "other plugins are not asked about {}: {problem}",
                ask.name()
            );
            false
        })
    }
}
