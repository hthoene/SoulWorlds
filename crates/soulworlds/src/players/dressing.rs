//! Puts away what a player carries when they come to a world or game mode with another set, and puts on
//! what belongs there. The core decides; see `core::carried::dress`.

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::{Ctx, Location, Player, Result, Uuid, scheduler};
use soulkit_server::trouble;
use soulworlds_core::access;
use soulworlds_core::carried::{Going, LastPlace, Record, Unread, dress};
use soulworlds_core::group::{Mode, Owner, Share, Wants};
use soulworlds_core::name::Key;
use soulworlds_core::named::Named as _;
use soulworlds_core::outside;
use soulworlds_core::view::View;

use super::outfit::{Goods, Numbers, Wearer};
use super::{Players, lock, now};
use crate::server::key_of;
use crate::travel::may;

/// Somebody who comes to a world, or to another game mode.
#[derive(Debug)]
pub(super) struct Came<'a> {
    /// The world they are in now, if it has a name SoulWorlds can read.
    pub to: Option<Key>,
    /// What belonged into the one they come from.
    pub home: &'a Wants,
    /// A game mode that changes, from one to another.
    pub modes: Option<(u32, u32)>,
}

/// Whoever has it keeps what they carry in a world or group, if the settings allow that.
const BYPASS_WORLD: &str = "soulworlds.inventories.bypass.world";
const BYPASS_GROUP: &str = "soulworlds.inventories.bypass.group";

impl Players {
    /// Gives a player what belongs into the world they are in now. Answers the record as it was noted, if
    /// it was.
    pub(super) fn dress(
        &self,
        ctx: &Ctx<'_>,
        player: Uuid,
        record: &mut Record,
        view: &View,
        came: Came<'_>,
    ) -> Result<Option<Record>> {
        if !view.has_inventories {
            return Ok(None);
        }
        let Some(here) = came.to else {
            return Ok(None);
        };
        // One call for all, as each costs about the same.
        let numbers = Numbers::read(ctx, player)?;
        // Death has its say first; what is left is looked at when they come back.
        if numbers.is_dead() {
            return Ok(None);
        }
        let set = &view.settings.inventories.share_handling;
        let now = now(view);
        let mut wants = now.wants(&here);
        if set.enable_bypass_permissions {
            wants = without_bypassed(view, &here, player, &wants);
        }
        let modes = if set.enable_gamemode_share_handling {
            let as_mode = |mode: u32| Mode(u8::try_from(mode).unwrap_or(0));
            let modes = came.modes.map(|(was, will)| (as_mode(was), as_mode(will)));
            Some(modes.unwrap_or((numbers.mode(), numbers.mode())))
        } else {
            None
        };
        let going = Going {
            wants: &wants,
            home: came.home,
            modes,
            now: &now,
        };
        let goods = self.goods()?;
        let mut closets = lock(&self.0.closets);
        let mut closet = closets.remove(&player.to_u128()).unwrap_or_default();
        drop(closets);
        let mut wearer = Wearer::new((ctx, player), goods, &mut closet, numbers);
        let result = dress(record, &going, &mut wearer);
        let noted = wearer.noted.take();
        lock(&self.0.closets).insert(player.to_u128(), closet);
        match result {
            Ok(unread) => {
                self.tell_unread(player, &here, unread);
                if noted.is_some() {
                    self.tell_dressed(player, view, &here, &wants);
                }
            }
            Err(why) => {
                trouble::note("the inventory of a player", &why);
                let line = Message::new("players.not-changed").arg(name_of(player));
                let line = line.arg(access::name(view, &here));
                self.0.worlds.tell(Sender::Console, line.tone(Tone::Error));
            }
        }
        Ok(noted)
    }

    /// Tells other plugins whose set a player has now.
    fn tell_dressed(&self, player: Uuid, view: &View, here: &Key, wants: &Wants) {
        let event = self.0.worlds.others().inventory;
        if !event.is_heard() {
            return;
        }
        let groups = wants.parts().iter().filter_map(|(owner, _)| match owner {
            Owner::Group(number) => view.groups().all().iter().find(|one| one.number == *number),
            Owner::World(_) => None,
        });
        let groups = groups.map(|group| group.name());
        let lines = outside::dressed(player.to_u128(), &outside::World::of(view, here), groups);
        event.tell_soon(vec![lines]);
    }

    pub(super) fn goods(&self) -> Result<&Goods> {
        if let Some(goods) = self.0.goods.get() {
            return Ok(goods);
        }
        let goods = Goods::new()?;
        Ok(self.0.goods.get_or_init(|| goods))
    }

    /// Makes everything ready that somebody who logs in has put away, on the login's own thread.
    pub(super) fn unpack(&self, player: Uuid, record: &Record) {
        let Ok(goods) = self.goods() else {
            // It is tried once more when it matters, and told there.
            return;
        };
        let mut closet = super::closet::Closet::default();
        for item in record.stored_items() {
            goods.unpack(&item, &mut closet);
        }
        let mut closets = lock(&self.0.closets);
        if closets.len() < AT_MOST {
            closets.insert(player.to_u128(), closet);
        }
    }

    /// Has what somebody joins with written down beside the game, so that their first change does not
    /// wait for it.
    pub(super) fn write_down(&self, ctx: &Ctx<'_>, player: Uuid) {
        if !self.view().has_inventories {
            return;
        }
        let written = self.goods().and_then(|goods| {
            let numbers = Numbers::read(ctx, player)?;
            let mut closet = lock(&self.0.closets)
                .remove(&player.to_u128())
                .unwrap_or_default();
            let found = Wearer::new((ctx, player), goods, &mut closet, numbers).pieces();
            lock(&self.0.closets).insert(player.to_u128(), closet);
            let pieces = found?;
            if !pieces.is_empty() {
                scheduler::run_async(move || {
                    for piece in pieces {
                        // Whoever needs it tries once more.
                        let _ = piece.form();
                    }
                })?;
            }
            Ok(())
        });
        if let Err(why) = written {
            trouble::note("the items of a player", &why);
        }
    }

    fn tell_unread(&self, player: Uuid, here: &Key, unread: Unread) {
        let view = self.view();
        let world = || access::name(&view, here);
        let mut lines = Vec::new();
        if !unread.shares.is_empty() {
            let names: Vec<_> = unread.shares.iter().map(Share::name).collect();
            let line = Message::new("players.unread-shares").arg(name_of(player));
            lines.push(line.arg(names.join(", ")).arg(world()));
        }
        if unread.items > 0 {
            let line = Message::new("players.unread-items").arg(name_of(player));
            lines.push(line.arg(unread.items).arg(world()));
        }
        for line in lines {
            self.0.worlds.tell(Sender::Console, line.tone(Tone::Error));
        }
    }

    /// The game mode of somebody changes, and each has a set of its own. On their owner, right before.
    pub fn changes_mode(&self, ctx: &Ctx<'_>, player: Uuid, modes: (u32, u32)) {
        self.change(ctx, player, |record, view| {
            let home = home(record, view);
            let came = Came {
                to: key_of(view, ctx.entity(player).location()?.world),
                home: &home,
                modes: Some(modes),
            };
            self.dress(ctx, player, record, view, came)
        });
    }

    /// Somebody is about to leave a place. If their world remembers it, it is noted.
    pub fn leaves_place(&self, ctx: &Ctx<'_>, player: Uuid, from: &Location, to: &Location) {
        if from.world == to.world {
            return;
        }
        self.note_place(ctx, player, from, Some(to));
    }

    /// Notes a place, unless one stays in the same group.
    fn note_place(&self, ctx: &Ctx<'_>, player: Uuid, at: &Location, to: Option<&Location>) {
        let view = self.view();
        let owner_at = |at: &Location| {
            let key = key_of(&view, at.world)?;
            let owner = now(&view).wants(&key).owner(Share::LastLocation)?;
            Some((key, owner))
        };
        let Some((key, owner)) = owner_at(at) else {
            return;
        };
        if to.and_then(owner_at).is_some_and(|(_, to)| to == owner) {
            return;
        }
        let place = LastPlace {
            world: now(&view).then(key),
            at: [at.pos.x, at.pos.y, at.pos.z],
            yaw: at.yaw,
            pitch: at.pitch,
        };
        self.change(ctx, player, |record, _| {
            record.set_last_location(owner, Some(&place));
            Ok(None)
        });
    }

    /// Somebody has died where they are. That is their last location there, or there is none any more.
    pub(super) fn note_death(&self, ctx: &Ctx<'_>, player: Uuid) -> Result<()> {
        let view = self.view();
        if !view.remembers_places() {
            return Ok(());
        }
        let at = ctx.entity(player).location()?;
        let set = &view.settings.inventories.sharables;
        if !set.reset_last_location_on_death {
            self.note_place(ctx, player, &at, None);
            return Ok(());
        }
        self.change(ctx, player, |record, view| {
            let owner = key_of(view, at.world)
                .and_then(|key| now(view).wants(&key).owner(Share::LastLocation));
            if let Some(owner) = owner {
                record.set_last_location(owner, None);
            }
            Ok(None)
        });
        Ok(())
    }
}

/// So many are made ready before they join. The others have it made when they need it.
const AT_MOST: usize = 4096;

/// What belongs into the world a record says its player is in.
pub(super) fn home(record: &Record, view: &View) -> Wants {
    let at = record.at();
    at.map_or_else(Wants::default, |at| now(view).wants_then(&at))
}

fn name_of(player: Uuid) -> Message {
    Message::text(Player::new(player).name().unwrap_or_default())
}

/// What is left of it for somebody who may keep what they carry here.
fn without_bypassed(view: &View, here: &Key, player: Uuid, wants: &Wants) -> Wants {
    let has = |node: &str, name: &str| {
        let node = format!("{node}.{}", name.to_lowercase());
        may(player.to_u128(), &node)
    };
    let entry = view.get(here).map(|world| &*world.entry.name);
    if has(BYPASS_WORLD, entry.unwrap_or_else(|| here.short())) {
        return Wants::default();
    }
    wants.without(|owner| {
        let Owner::Group(number) = owner else {
            return false;
        };
        let group = view.groups().all().iter().find(|one| one.number == number);
        group.is_some_and(|group| has(BYPASS_GROUP, group.name()))
    })
}
