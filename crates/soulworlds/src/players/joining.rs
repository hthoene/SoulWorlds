//! Where somebody appears. All of it is found out while they log in, on the login's own thread: the
//! game itself only takes the answer.

use std::cell::RefCell;
use std::mem;
use std::sync::Arc;
use std::sync::mpsc::{Sender as Tell, channel};
use std::time::{Duration, Instant};

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::abi::game_mode;
use soulkit_server::sdk::event::SpawnLocationEvent;
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulkit_server::sdk::{Location, OfflinePlayer, Owner, Player, Uuid, Vec3, World, scheduler};
use soulkit_server::{by_target, trouble};
use soulworlds_core::access;
use soulworlds_core::carried::{Brought, Destination, LastPlace, Stand, first_place, stand};
use soulworlds_core::destination::{Reader, Spot, Target};
use soulworlds_core::name::Key;
use soulworlds_core::view::View;

use super::seek::{seek, seek_bed};
use super::{Lasts, Players, data, lock, now, respawn_point, saved_point};
use crate::opened::{find, open};
use crate::rest::Hold;
use crate::travel::{Around, Point, may, search};

/// A login takes no longer, not even with resource packs to load.
const LOGIN: Duration = Duration::from_secs(3600);
/// Until somebody who logs in is in the game. The server tells if they are not coming; this is for the
/// case that it does not.
const ARRIVING: Duration = Duration::from_secs(300);
/// So many can log in at the same time. The oldest plan goes if there are more.
const AT_MOST: usize = 4096;

/// What was found out about somebody while they logged in.
#[derive(Debug)]
pub struct Plan {
    /// The world the server has saved with them. If it has another one by the time they appear, they
    /// have been in the game since then. `None`: they were in the game.
    saved: Option<Box<str>>,
    /// Where they appear; `None`: where the server puts them.
    to: Option<Location>,
    /// Where they were in a world they cannot be in now.
    pub kept: Option<LastPlace>,
    /// Where they were last, if they appear somewhere else.
    pub was: Option<LastPlace>,
    /// What an import has for them.
    pub brought: Option<Brought>,
    since: Instant,
}

/// Somebody who is about to join.
#[derive(Debug, Default)]
pub struct Coming {
    /// The worlds they may appear in.
    holds: Vec<Hold>,
    /// How many logins of theirs have not ended: one can break off while the next has begun.
    logins: u32,
}

/// Somebody who logs in.
struct Arriving<'a> {
    player: Uuid,
    /// `None` for somebody new, or who is still in the game.
    data: Option<&'a Compound>,
    /// Until when the login may wait.
    until: Instant,
    /// The worlds they may appear in, which do not go meanwhile.
    holds: RefCell<Vec<Hold>>,
}

impl Arriving<'_> {
    fn may(&self, node: &str) -> bool {
        may(self.player.to_u128(), node)
    }

    /// Waits for an answer from another thread.
    fn wait<T>(&self, ask: impl FnOnce(Tell<T>)) -> Option<T> {
        let (tell, told) = channel();
        ask(tell);
        // The sandbox runs one call at a time, so there nobody would answer.
        if by_target(true, false) {
            let left = self.until.saturating_duration_since(Instant::now());
            told.recv_timeout(left).ok()
        } else {
            told.try_recv().ok()
        }
    }

    fn is_floating(&self) -> bool {
        let mode = self.data.and_then(|data| data.get("playerGameType"));
        let mode = mode.and_then(Nbt::as_i64);
        let floating = [game_mode::CREATIVE, game_mode::SPECTATOR].map(i64::from);
        mode.is_some_and(|mode| floating.contains(&mode))
    }
}

impl Players {
    /// Somebody logs in. On the login's own thread, which may wait.
    pub fn expect(&self, player: Uuid) {
        let began = Instant::now();
        lock(&self.0.coming)
            .entry(player.to_u128())
            .or_default()
            .logins += 1;
        self.0.gate.wait(player.to_u128());
        let wait = self.view().settings.spawn.wait_on_join;
        let until = began + Duration::from_secs(wait.into());
        // Somebody may log in while they are still there. Then what is saved is older than they are.
        let is_here = Player::new(player).position().is_ok();
        let data = if is_here {
            None
        } else {
            match saved_data(player) {
                Ok(data) => data,
                Err(why) => return trouble::note("reading the data of a player", &why),
            }
        };
        let saved = data.as_ref().and_then(data::saved_world);
        let mut record = data.as_ref().map(data::saved_record);
        let import = data.as_ref().zip(record.as_mut());
        let brought = import.and_then(|(data, record)| self.read_import(player, data, record));
        if let Some(record) = record.as_ref().filter(|_| self.view().has_inventories) {
            self.0.lasts.follow(&self.view(), player.to_u128(), record);
            self.unpack(player, record);
        }
        let was = data.as_ref().and_then(data::saved_place).zip(record);
        let was = was.and_then(|((at, [yaw, pitch]), record)| {
            let world = record.at().filter(|at| Some(&at.key) == saved.as_ref())?;
            Some(LastPlace {
                world,
                at,
                yaw,
                pitch,
            })
        });
        let who = Arriving {
            player,
            data: data.as_ref(),
            until,
            holds: RefCell::default(),
        };
        let (to, kept) = if is_here || data.is_none() {
            (self.begin_at(&who, !is_here, false), None)
        } else {
            self.come_back(&who)
        };
        let mut coming = lock(&self.0.coming);
        let coming_one = coming.entry(player.to_u128()).or_default();
        let former = mem::replace(&mut coming_one.holds, who.holds.take());
        drop(coming);
        // Not under the lock.
        drop(former);
        let plan = Plan {
            saved: (!is_here).then(|| saved.map_or_else(Box::default, |key| key.as_str().into())),
            to,
            kept,
            was: was.filter(|_| to.is_some()),
            brought,
            since: began,
        };
        let mut plans = lock(&self.0.plans);
        plans.retain(|_, plan| began.duration_since(plan.since) < LOGIN);
        plans.remove(&player.to_u128());
        if plan.to.is_none() && plan.kept.is_none() && plan.brought.is_none() {
            return;
        }
        if plans.len() >= AT_MOST {
            let oldest = plans.iter().min_by_key(|(_, plan)| plan.since);
            if let Some(oldest) = oldest.map(|(player, _)| *player) {
                plans.remove(&oldest);
            }
        }
        plans.insert(player.to_u128(), plan);
    }

    /// A login has ended before they were in the game. Nothing waits for them any more, unless another
    /// login of theirs goes on.
    pub fn gave_up(&self, player: Uuid) {
        let id = player.to_u128();
        let mut all = lock(&self.0.coming);
        if let Some(coming) = all.get_mut(&id) {
            coming.logins = coming.logins.saturating_sub(1);
            if coming.logins > 0 {
                return;
            }
        }
        let coming = all.remove(&id);
        drop(all);
        // Not under the lock.
        drop(coming);
        lock(&self.0.plans).remove(&id);
        // Somebody in the game has tried to come once more.
        if Player::new(player).position().is_err() {
            lock(&self.0.closets).remove(&id);
            self.0.lasts.forget(id);
        }
    }

    /// Finds out where somebody appears who was here before.
    fn come_back(&self, who: &Arriving<'_>) -> (Option<Location>, Option<LastPlace>) {
        let none = (None, None);
        let Some((data, saved)) = who
            .data
            .and_then(|data| Some((data, data::saved_world(data)?)))
        else {
            return none;
        };
        let record = data::saved_record(data);
        let since = record.at().is_none().then(|| last_visit(who.player));
        let stand_now = |view: &View| {
            let may = |node: &str| who.may(node);
            stand(&record, &saved, since.flatten(), &now(view), &may)
        };
        self.hold(who, saved.clone());
        let mut found = stand_now(&self.view());
        if let Stand::Opening(world) = &found {
            self.wait_for_world(who, world);
            found = stand_now(&self.view());
        }
        let away = match &found {
            Stand::There | Stand::Renamed(_) => None,
            Stand::Opening(_) => Some(
                record
                    .at()
                    .unwrap_or_else(|| now(&self.view()).then(saved.clone())),
            ),
            Stand::Away(world) => Some(world.clone()),
        };
        let place = data::saved_place(data);
        let kept = away
            .clone()
            .zip(place)
            .map(|(world, (at, [yaw, pitch]))| LastPlace {
                world,
                at,
                yaw,
                pitch,
            });
        let to = self.begin_at(who, false, away.is_some());
        let to = to.or_else(|| match &found {
            Stand::Renamed(world) => {
                let world = open(&self.view(), world)?;
                let ([x, y, z], [yaw, pitch]) = place?;
                Some(Location {
                    world: world.0,
                    pos: Vec3 { x, y, z },
                    yaw,
                    pitch,
                })
            }
            // As long as there is no world of this name the server puts them there itself.
            Stand::Away(_) if matches!(find(&saved), Ok(Some(_))) => self.at_main(who),
            _ => None,
        });
        (to, kept)
    }

    /// The first destination of the settings that somebody can appear at.
    fn begin_at(&self, who: &Arriving<'_>, is_new: bool, is_away: bool) -> Option<Location> {
        let view = self.view();
        let may = |node: &str| who.may(node);
        let mut all = first_place(&view.settings.spawn, is_new, is_away, &may);
        all.find_map(|to| match self.place_for(who, to) {
            Ok(place) => Some(place),
            Err(why) => {
                let line = Message::new("players.destination").arg(to.setting);
                self.warn(to.setting, line.arg(why));
                None
            }
        })
    }

    /// Keeps a world from going until they have joined, which nobody tells if they never do.
    fn hold(&self, who: &Arriving<'_>, world: Key) {
        let hold = self.0.rests.hold_for(world, ARRIVING);
        who.holds.borrow_mut().push(hold);
    }

    /// Waits until a world is open that is not, but will be for them.
    fn wait_for_world(&self, who: &Arriving<'_>, world: &Key) {
        self.hold(who, world.clone());
        if !self.view().will_come(world) {
            return;
        }
        who.wait(|tell| {
            self.0.rests.visit(world.clone(), move |opened| {
                // The login may have gone on without it.
                let _ = tell.send(opened);
            });
        });
    }

    /// Where a destination is for somebody who logs in.
    fn place_for(&self, who: &Arriving<'_>, to: Destination<'_>) -> Result<Location, Message> {
        let view = self.view();
        let target = resolve(&view, who, &self.0.lasts, to.text)?;
        let key = &target.world;
        let may = |node: &str| who.may(node);
        access::has_access(&view, key, &may).map_err(|why| why.message())?;
        self.wait_for_world(who, key);
        let view = self.view();
        let not_loaded = || Message::new("travel.not-loaded").arg(access::name(&view, key));
        let world = open(&view, key).ok_or_else(not_loaded)?;
        let at = match target.spot {
            Spot::Spawn { yaw } => {
                let spawn = self.0.spawns.of(world).ok_or_else(not_loaded)?;
                yaw.map_or(spawn, |yaw| Location {
                    yaw,
                    pitch: 0.0,
                    ..spawn
                })
            }
            Spot::At {
                at: [x, y, z],
                pitch,
                yaw,
            } => Location {
                world: world.0,
                pos: Vec3 { x, y, z },
                yaw,
                pitch,
            },
        };
        if target.needs_bed {
            let has_bed = who.wait(|tell| {
                seek_bed(at, move |has_bed| {
                    // The login may have gone on without it.
                    let _ = tell.send(has_bed);
                });
            });
            if has_bed == Some(false) {
                return Err(Message::new("travel.no-bed"));
            }
        }
        let search = search(&view.settings.teleport, target.is_exact, who.is_floating());
        let place = who.wait(|tell| {
            seek(at, true, search, move |place| {
                // The same.
                let _ = tell.send(place);
            });
        });
        let nowhere = || Message::new("players.no-destination-place").arg(to.text);
        place.flatten().ok_or_else(nowhere)
    }

    /// A safe place at the spawn of the main world, or the spawn itself.
    fn at_main(&self, who: &Arriving<'_>) -> Option<Location> {
        let view = self.view();
        let spawn = self.0.spawns.of(open(&view, &Key::main())?)?;
        let search = search(&view.settings.teleport, false, who.is_floating());
        let place = who.wait(|tell| {
            seek(spawn, true, search, move |place| {
                // The login may have gone on without it.
                let _ = tell.send(place);
            });
        });
        Some(place.flatten().unwrap_or(spawn))
    }

    /// Somebody appears now. Everything is known, and nothing waits.
    pub fn appears(&self, event: &mut SpawnLocationEvent<'_>) {
        let plans = lock(&self.0.plans);
        let plan = plans.get(&event.player().to_u128());
        let is_meant = |plan: &&Plan| {
            let saved = plan.saved.as_deref();
            saved.is_none_or(|saved| saved == event.saved_dimension())
        };
        let to = plan.filter(is_meant).and_then(|plan| plan.to);
        drop(plans);
        let Some(to) = to else {
            return;
        };
        if World(to.world).dimension().is_ok() {
            event.set_location(to);
        } else if let Some(spawn) = self.main_spawn() {
            event.set_location(spawn);
        }
    }

    pub(super) fn main_spawn(&self) -> Option<Location> {
        self.0.spawns.of(open(&self.view(), &Key::main())?)
    }
}

fn saved_data(player: Uuid) -> soulkit_server::sdk::Result<Option<Compound>> {
    let data = OfflinePlayer::of(player).saved_data()?;
    data.map(|data| Compound::from_bytes(&data)).transpose()
}

/// When somebody was here last, in seconds since 1970.
fn last_visit(player: Uuid) -> Option<u64> {
    let times = OfflinePlayer::of(player).play_times().ok()??;
    u64::try_from(times.last_played / 1000).ok()
}

/// Reads a destination and finds out where it is.
fn resolve(
    view: &Arc<View>,
    who: &Arriving<'_>,
    lasts: &Lasts,
    text: &str,
) -> Result<Target, Message> {
    let loaded = |text: &str| {
        let key = Key::parse(text)?;
        matches!(find(&key), Ok(Some(_))).then_some(key)
    };
    let reader = Reader {
        view,
        loaded: &loaded,
    };
    let to = reader.read(text)?;
    let id = who.player.to_u128();
    let around = |point| Around::new(Arc::clone(view), id, Sender::Console, point, lasts.clone());
    let first = around(Point::Unknown);
    let found = to.resolve(&first);
    let point = match first.wants() {
        None => return found,
        Some(own) if own == who.player && who.data.is_some() => {
            who.data.and_then(|data| saved_point(view, data))
        }
        // Only the world of a player in the game knows the respawn point of now. They can still be
        // there themselves.
        Some(other) => {
            let point = who.wait(|tell| {
                let asked = scheduler::run_on(Owner::of_entity(other), 0, move |ctx| {
                    // The login may have gone on without it.
                    let _ = tell.send(respawn_point(ctx, other)?);
                    Ok(())
                });
                if let Err(why) = asked {
                    trouble::note("asking for a respawn point", &why);
                }
            });
            point.flatten()
        }
    };
    to.resolve(&around(Point::Found(point)))
}
