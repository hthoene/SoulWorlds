//! Time for those who follow in the background.

use soulkit_api::sdk::Ctx;
use soulkit_api::{Function, record};

use crate::{SOULWORLDS, WorldChanged};

record! {
    /// What a plugin follows.
    pub struct News {
        /// The number in the event `soulworlds:world`.
        news: u64,
    }
}

/// Asks SoulWorlds to wait. Only while the event is being told; afterwards it is `not-found`.
pub const WAIT: Function<News, ()> = Function::open(
    "news.wait",
    "Asks for time to follow what `soulworlds:world` tells, while the event is handled. The work counts \
     as unfinished until `news.done`, for 30 seconds at most.",
);

/// Says that the data are on the disk.
pub const DONE: Function<News, ()> = Function::open(
    "news.done",
    "Says that this plugin has followed and its data are on the disk.",
);

/// Work that SoulWorlds waits for, until this is dropped.
#[derive(Debug)]
#[must_use = "SoulWorlds waits only until it is dropped"]
pub struct Follow(Option<u64>);

/// Keeps what has become of a world unfinished while your plugin follows it in the background: take
/// the answer there, and drop it once your data are on the disk. After a crash before that you hear the
/// event again.
pub fn follow(ctx: &Ctx<'_>, world: &WorldChanged) -> Follow {
    let news = world.news;
    let waits = |news: &u64| SOULWORLDS.call(ctx, &WAIT, News { news: *news }).is_ok();
    Follow(news.filter(waits))
}

impl Drop for Follow {
    fn drop(&mut self) {
        if let Some(news) = self.0.take() {
            // If SoulWorlds has gone or has given up, nobody waits.
            let _ = SOULWORLDS.call_from_thread(&DONE, News { news });
        }
    }
}
