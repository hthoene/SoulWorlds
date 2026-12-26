//! Looks at and changes the sets of a player from outside, wherever they are.
//!
//! ```mermaid
//! flowchart LR
//!     asked["asked"] --> here{"in the game?"}
//!     here -- yes --> owner["on their owner"]
//!     here -- no --> saved["beside the game, in the saved data"]
//!     owner -- they left --> asked
//!     saved -- they join --> asked
//! ```
//!
//! Between reading and writing saved data nobody can have joined: a login waits for the few
//! milliseconds that takes, and whoever got in before is asked again where they are now.

use std::collections::HashMap;
use std::mem;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::by_target;
use soulkit_server::sdk::nbt::Compound;
use soulkit_server::sdk::{Ctx, Error, ErrorCode, OfflinePlayer, Owner, Player, Uuid, scheduler};
use soulkit_server::trouble;
use soulworlds_core::carried::changes::{Change, Sets, catch_up, gather};
use soulworlds_core::carried::{Body, Order, Owed, Record, Seat, Told, Unread, run};
use soulworlds_core::group::{self, Mode, Wants};
use soulworlds_core::view::View;

use super::closet::Closet;
use super::dressing::home;
use super::outfit::{Goods, Numbers, Wearer};
use super::saved::Saved;
use super::{Players, data, lock, now};
use crate::works;

/// How often it is tried, and how many ticks lie between: about a minute for somebody who joins, or is
/// dead.
const TRIES: u32 = 240;
const LATER: u64 = 5;
/// A login waits no longer for whoever writes the data of its player.
const LOGIN: Duration = Duration::from_secs(10);

/// What is wanted of a player.
#[derive(Clone, Debug)]
pub enum Ask {
    /// All changes that are noted for them.
    CatchUp,
    /// A copy of sets, for somebody else.
    Gather(Option<Vec<group::Owner>>, Vec<Mode>),
    /// Something with single items.
    Do(Order),
    /// What they owe others.
    Owed,
}

/// What comes of it.
#[derive(Debug)]
pub enum Reply {
    Done,
    Sets(Sets),
    Told(Told),
    Owed(Vec<Owed>),
}

/// Why nothing comes of it.
#[derive(Debug)]
pub enum Failed {
    /// They have never been here.
    Unknown,
    /// They are joining, or dead, and that does not end.
    Busy,
    /// The server is stopping.
    Over,
    /// Something cannot be read or written.
    Refused(String),
}

/// Told on the thread it was done on: the owner of the player, or beside the game.
type Then = Box<dyn FnOnce(&Players, Result<Reply, Failed>) + Send>;

/// Something that is wanted, until somebody is told.
struct Request {
    players: Players,
    player: Uuid,
    ask: Ask,
    then: Option<Then>,
    tries: u32,
}

/// A request on its way to a player. If they are gone by then, it is asked once more.
struct Letter(Option<Request>);

impl Drop for Letter {
    fn drop(&mut self) {
        if let Some(request) = self.0.take() {
            request.again();
        }
    }
}

/// Players whose saved data are being changed, and whether they have joined since.
#[derive(Debug, Default)]
pub struct Gate {
    busy: Mutex<HashMap<u128, bool>>,
    free: Condvar,
}

impl Gate {
    /// Has somebody's saved data to itself; `None` if somebody else is at it.
    pub(super) fn hold(&self, player: u128) -> Option<Held<'_>> {
        self.enter(player).then_some(Held(self, player))
    }

    /// `false` if somebody else is at it.
    fn enter(&self, player: u128) -> bool {
        let mut busy = lock(&self.busy);
        let is_free = !busy.contains_key(&player);
        if is_free {
            busy.insert(player, false);
        }
        is_free
    }

    fn has_joined(&self, player: u128) -> bool {
        lock(&self.busy).get(&player).copied().unwrap_or(false)
    }

    fn leave(&self, player: u128) {
        lock(&self.busy).remove(&player);
        self.free.notify_all();
    }

    /// Somebody logs in, on the login's own thread: waits until their data are whole.
    pub fn wait(&self, player: u128) {
        // In the sandbox nothing runs beside a login.
        if !by_target(true, false) {
            return;
        }
        let until = Instant::now() + LOGIN;
        let mut busy = lock(&self.busy);
        while busy.contains_key(&player) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            let woken = self.free.wait_timeout(busy, left);
            busy = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Somebody is in the game.
    pub fn joined(&self, player: u128) {
        if let Some(has_joined) = lock(&self.busy).get_mut(&player) {
            *has_joined = true;
        }
    }
}

/// Saved data nobody else changes as long as this is there.
pub(super) struct Held<'a>(&'a Gate, u128);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.leave(self.1);
    }
}

/// What is known about the moment.
struct Moment<'a> {
    view: &'a View,
    changes: &'a [std::sync::Arc<Change>],
    player: u128,
    mode: Mode,
}

/// Does it, whatever kind of body the player has at the moment.
fn perform<B: Body>(
    ask: &Ask,
    moment: &Moment<'_>,
    record: &mut Record,
    body: &mut B,
) -> Result<(Reply, Unread), B::Error> {
    let home: Wants = home(record, moment.view);
    let own = &moment.view.settings.inventories.share_handling;
    let seat = Seat {
        home: &home,
        mode: own.enable_gamemode_share_handling.then_some(moment.mode),
        now: &now(moment.view),
    };
    let when = (moment.player, works::now());
    let unread = catch_up(record, when, moment.changes, &seat, body)?;
    let reply = match ask {
        Ask::CatchUp => Reply::Done,
        Ask::Gather(of, modes) => Reply::Sets(gather(record, of.as_deref(), modes, &seat, body)?),
        Ask::Do(order) => Reply::Told(run(order, record, &seat, body)?),
        Ask::Owed => Reply::Owed(record.owed()),
    };
    Ok((reply, unread.unwrap_or_default()))
}

impl Players {
    /// Does something with the sets of a player. `then` is told how it went, and runs once.
    pub fn reach(
        &self,
        player: u128,
        ask: Ask,
        then: impl FnOnce(&Self, Result<Reply, Failed>) + Send + 'static,
    ) {
        let request = Request {
            players: self.clone(),
            player: Uuid::from_u128(player),
            ask,
            then: Some(Box::new(then)),
            tries: 0,
        };
        request.begin();
    }

    /// Does all changes that are noted for somebody who is about to be dressed. On their owner.
    pub(super) fn catch_up(
        &self,
        player: Uuid,
        record: &mut Record,
        view: &View,
        wearer: &mut Wearer<'_, '_>,
    ) {
        if record.done() >= self.0.newest() || view.groups().is_closed {
            return;
        }
        let moment = Moment {
            view,
            changes: &self.0.changes(),
            player: player.to_u128(),
            mode: wearer.mode(),
        };
        match perform(&Ask::CatchUp, &moment, record, wearer) {
            Ok((_, unread)) => self.tell_unread(player, record, unread),
            Err(why) => self.tell_failed(player, &why.to_string()),
        }
    }

    /// The same for somebody in the game whose record gets something that is newer than those changes.
    /// `false` if that has to wait.
    pub(super) fn catch_up_first(
        &self,
        ctx: &Ctx<'_>,
        player: Uuid,
        record: &mut Record,
        view: &View,
    ) -> soulkit_server::sdk::Result<bool> {
        if record.done() >= self.0.newest() {
            return Ok(true);
        }
        let numbers = Numbers::read(ctx, player)?;
        if numbers.is_dead() {
            return Ok(false);
        }
        let goods = self.goods()?;
        let mut closet = self.take_closet(player);
        let mut wearer = Wearer::new((ctx, player), goods, &mut closet, numbers);
        self.catch_up(player, record, view, &mut wearer);
        self.put_closet(player, closet);
        Ok(record.done() >= self.0.newest())
    }

    /// The same for somebody who is away and whose saved data nobody else has at the moment. `false` if
    /// they have joined meanwhile.
    pub(super) fn catch_up_away(&self, player: Uuid) -> Result<bool, Failed> {
        let request = Request {
            players: self.clone(),
            player,
            ask: Ask::CatchUp,
            then: None,
            tries: 0,
        };
        request.edit().map(|reply| reply.is_some())
    }

    pub(super) fn tell_failed(&self, player: Uuid, why: &str) {
        let line = Message::new("inventory.not-changed").arg(super::dressing::name_of(player));
        let line = line.arg(Message::text(why.to_owned())).tone(Tone::Error);
        self.0.worlds.tell(Sender::Console, line);
    }
}

impl Request {
    fn end(mut self, result: Result<Reply, Failed>) {
        if let Some(then) = self.then.take() {
            then(&self.players, result);
        }
    }

    fn begin(self) {
        let is_here = Player::new(self.player).position().is_ok();
        let asked = if is_here {
            let owner = Owner::of_entity(self.player);
            let mut letter = Letter(Some(self));
            scheduler::run_on(owner, 0, move |ctx| {
                if let Some(request) = letter.0.take() {
                    request.here(ctx);
                }
                Ok(())
            })
        } else {
            let mut letter = Letter(Some(self));
            scheduler::run_async(move || {
                if let Some(request) = letter.0.take() {
                    request.away();
                }
            })
        };
        if let Err(why) = asked {
            trouble::note("looking for a player", &why);
        }
    }

    fn again(mut self) {
        self.tries += 1;
        if self.tries > TRIES {
            return self.end(Err(Failed::Busy));
        }
        // Whoever cannot be asked any more is still told, so it is not in the task alone.
        let kept = std::sync::Arc::new(Mutex::new(Some(self)));
        let own = std::sync::Arc::clone(&kept);
        let asked = scheduler::run_on(Owner::Background, LATER, move |_| {
            let request = lock(&own).take();
            if let Some(request) = request {
                request.begin();
            }
            Ok(())
        });
        if asked.is_err() {
            let request = lock(&kept).take();
            if let Some(request) = request {
                request.end(Err(Failed::Over));
            }
        }
    }

    /// On the owner of the player, who is in the game.
    fn here(self, ctx: &Ctx<'_>) {
        let players = self.players.clone();
        let mut result = Err(Failed::Busy);
        let numbers = match Numbers::read(ctx, self.player) {
            Ok(numbers) if !numbers.is_dead() => numbers,
            Ok(_) => return self.again(),
            Err(why) => return self.end(Err(Failed::Refused(why.to_string()))),
        };
        players.change(ctx, self.player, |record, view| {
            let mode = numbers.mode();
            let moment = Moment {
                view,
                changes: &players.0.changes(),
                player: self.player.to_u128(),
                mode,
            };
            let goods = players.goods()?;
            let mut closet = players.take_closet(self.player);
            let mut wearer = Wearer::new((ctx, self.player), goods, &mut closet, numbers);
            let done = perform(&self.ask, &moment, record, &mut wearer);
            let noted = wearer.noted.take();
            players.put_closet(self.player, closet);
            result = match done {
                Ok((reply, unread)) => {
                    players.tell_unread(self.player, record, unread);
                    Ok(reply)
                }
                Err(why) => Err(Failed::Refused(why.to_string())),
            };
            Ok(noted)
        });
        self.end(result);
    }

    /// Beside the game, with what the server has saved of somebody who is away.
    fn away(self) {
        let gate = &self.players.0.gate;
        let player = self.player.to_u128();
        if !gate.enter(player) {
            return self.again();
        }
        let result = self.edit();
        gate.leave(player);
        match result {
            Ok(Some(reply)) => self.end(Ok(reply)),
            Ok(None) => self.again(),
            Err(failed) => self.end(Err(failed)),
        }
    }

    /// `None` if they have joined meanwhile.
    fn edit(&self) -> Result<Option<Reply>, Failed> {
        let refused = |why: Error| Failed::Refused(why.to_string());
        let (players, who) = (&self.players, OfflinePlayer::of(self.player));
        let bytes = who.saved_data().map_err(refused)?.ok_or(Failed::Unknown)?;
        let data = Compound::from_bytes(&bytes).map_err(refused)?;
        drop(bytes);
        if data::is_damaged(&data) {
            return Err(Failed::Refused("the record cannot be read".into()));
        }
        let mut record = data::saved_record(&data);
        let mut body = Saved::new(data, players.goods().map_err(refused)?);
        let view = players.view();
        let moment = Moment {
            view: &view,
            changes: &players.0.changes(),
            player: self.player.to_u128(),
            mode: body.mode(),
        };
        let done = perform(&self.ask, &moment, &mut record, &mut body);
        let (reply, unread) = done.map_err(refused)?;
        if let Some(new) = body.changed() {
            if players.0.gate.has_joined(self.player.to_u128()) {
                return Ok(None);
            }
            match who.save_data(&new) {
                Ok(()) => {}
                Err(why) if why.code() == ErrorCode::WrongPhase => return Ok(None),
                Err(why) => return Err(refused(why)),
            }
            players.tell_unread(self.player, &record, unread);
        }
        Ok(Some(reply))
    }
}

impl Players {
    pub(super) fn goods(&self) -> soulkit_server::sdk::Result<&Goods> {
        if let Some(goods) = self.0.goods.get() {
            return Ok(goods);
        }
        let goods = Goods::new()?;
        Ok(self.0.goods.get_or_init(|| goods))
    }

    /// The items of a player that are ready, for as long as they are at hand.
    pub(super) fn take_closet(&self, player: Uuid) -> Closet {
        let mut closets = lock(&self.0.closets);
        mem::take(closets.entry(player.to_u128()).or_default())
    }

    pub(super) fn put_closet(&self, player: Uuid, closet: Closet) {
        lock(&self.0.closets).insert(player.to_u128(), closet);
    }
}
