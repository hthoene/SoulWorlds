//! Portals of worlds: boxes that do something with whoever enters them.
//!
//! ```mermaid
//! flowchart LR
//!     step["a step into a box"] --> may["may they, is it time"] --> act{"what it does"}
//!     act --> journey["destination: a journey, which also takes the price"]
//!     act --> pay["price"] --> line["command, or word to the proxy"]
//! ```
//!
//! | Module | For |
//! |---|---|
//! | `enter` | who enters, on foot or riding, and whether they may |
//! | `act` | what the portal does with them |
//! | `beings` | beings and vehicles without players |
//! | `fill` | water, lava and purple blocks |
//! | `wand` | selecting a box |

mod act;
mod beings;
mod enter;
mod fill;
mod wand;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit::selection::{Area, Request, Selection};
use soulkit_server::Wake;
use soulkit_server::sdk::event::PlayerLeave;
use soulkit_server::sdk::{Concurrent, Load, Owner, Result, Uuid, scheduler, services};
use soulkit_server::trouble;
use soulworlds_commands::Portals;
use soulworlds_core::portal::{Portal, Selected, selected};
use soulworlds_core::view::View;

use self::beings::Beings;
use self::wand::Corners;
use crate::plugin::SoulWorlds;
use crate::travel::Journeys;
use crate::worlds::Worlds;

/// The plugin that keeps selections, and its event that sets one.
const EDITOR: &str = "souledit";
const SELECT: &str = "souledit:select";

/// Everything about portals. Clones share it.
#[derive(Clone)]
pub struct Gates(Arc<Shared>);

struct Shared {
    worlds: Worlds,
    journeys: Journeys,
    players: Mutex<HashMap<u128, Own>>,
    beings: Mutex<Beings>,
    /// Clicks with the wand. They rest until somebody has asked for one.
    clicks: Wake<()>,
    select: u32,
}

/// What a player does with portals, as long as they are in the game.
#[derive(Debug, Default)]
struct Own {
    /// When a portal has worked for them last.
    last: Option<Instant>,
    /// Whether portals only tell what they are.
    is_told: bool,
    /// The portal commands are about.
    chosen: Option<Box<str>>,
    /// What was selected with the wand, for whoever has one.
    corners: Option<Corners>,
}

impl fmt::Debug for Gates {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gates")
            .field("players", &self.0.players)
            .finish_non_exhaustive()
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Gates {
    /// Belongs into `load`.
    pub fn new(
        load: &mut Load<SoulWorlds, Concurrent>,
        worlds: Worlds,
        journeys: Journeys,
    ) -> Result<Self> {
        let mut clicks = Wake::default();
        clicks.add((), wand::register(load)?);
        clicks.rest(|()| false);
        load.on::<PlayerLeave>().handle(|plugin, _, event| {
            let player = event.player().to_u128();
            lock(&plugin.gates.0.players).remove(&player);
            Ok(())
        })?;
        let me = Self(Arc::new(Shared {
            select: load.event_kind(SELECT)?,
            players: Mutex::default(),
            beings: Mutex::default(),
            clicks,
            worlds,
            journeys,
        }));
        let weak = Arc::downgrade(&me.0);
        me.0.worlds.follow(move |view| {
            if let Some(me) = weak.upgrade() {
                Self(me).look_after_beings(view);
            }
        });
        Ok(me)
    }

    fn view(&self) -> Arc<View> {
        self.0.worlds.view()
    }

    /// Does something with what a player has here.
    fn own<R>(&self, player: u128, edit: impl FnOnce(&mut Own) -> R) -> R {
        edit(lock(&self.0.players).entry(player).or_default())
    }

    /// The same for somebody who has done something with portals already.
    fn own_if_any<R>(&self, player: u128, look: impl FnOnce(&Own) -> R) -> Option<R> {
        lock(&self.0.players).get(&player).map(look)
    }

    fn tell(&self, player: u128, line: Message) {
        self.0.worlds.tell(Sender::Player(player), line);
    }
}

/// What the plugin for selections says about a player; `None` if there is none.
fn editor(player: u128) -> Option<String> {
    let answer = services::placeholder(EDITOR, "selection", Some(Uuid::from_u128(player)));
    answer.ok().flatten()
}

impl Portals for Gates {
    fn selected(&self, player: u128) -> std::result::Result<Selected, Message> {
        if let Some(text) = editor(player) {
            return selected(&text);
        }
        let own = self.own(player, |own| own.corners.as_ref().and_then(Corners::area));
        own.ok_or_else(|| Message::new("portal.nothing-selected"))
    }

    fn give_wand(&self, player: u128) -> std::result::Result<Message, Message> {
        Ok(self.wand(player))
    }

    fn chosen(&self, player: u128) -> Option<String> {
        self.own(player, |own| own.chosen.as_deref().map(str::to_owned))
    }

    fn choose(&self, player: u128, portal: &Portal) {
        self.own(player, |own| own.chosen = Some(portal.name.clone()));
        if editor(player).is_none() {
            return;
        }
        let area = Area::Cuboid([portal.area.min(), portal.area.max()]);
        let world = portal.world.to_string();
        let request = Request {
            player,
            selection: Some(Selection::Area { world, area }),
        };
        let (request, select) = (request.to_string(), self.0.select);
        let owner = Owner::of_entity(Uuid::from_u128(player));
        let asked = scheduler::run_on(owner, 0, move |ctx| {
            // One in a world that is not loaded cannot be shown.
            ctx.fire(select, request.as_bytes()).map(drop)
        });
        if let Err(error) = asked {
            trouble::note("selecting a portal", &error);
        }
    }

    fn debug(&self, player: u128, wanted: Option<bool>) -> bool {
        self.own(player, |own| {
            own.is_told = wanted.unwrap_or(!own.is_told);
            own.is_told
        })
    }

    fn clear(&self, portal: &Portal) {
        self.clear_purple(portal);
    }
}
