//! The menu of a set somebody else has: what lies in it, and for whoever may change it, items out of it
//! and into it.
//!
//! The menu only shows. A click takes an item out of the one set and puts it into the other through
//! [`Players::pass`], and what the menu shows is read again afterwards. An item that was taken by
//! somebody else in the meantime, or used, is not there to be taken a second time.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::abi::events::click;
use soulkit_server::sdk::event::{ClickEvent, DragEvent};
use soulkit_server::sdk::{
    Ctx, Error, ItemMeta, ItemStack, LockedSlots, Menu, Owner, Result, Text, Uuid, scheduler,
};
use soulkit_server::trouble;
use soulworlds_core::carried::{Order, Owed, Spot, Told, unwrap, wrap};
use soulworlds_core::group::{self, Mode, Share, Shares};

use super::closet::Closet;
use super::outfit::{Goods, Thing};
use super::passing::number;
use super::reach::{Ask, Failed, Reply};
use super::{Players, data, lock};

/// What somebody wants to look at.
#[derive(Clone, Debug)]
pub struct Wanted {
    /// Whose sets, and the name.
    pub player: u128,
    pub name: Message,
    /// The world or group, by name.
    pub place: Message,
    /// Which sets belong there.
    pub of: Vec<(group::Owner, Shares)>,
    pub mode: Option<Mode>,
    /// The ender chest instead of the inventory.
    pub is_ender_chest: bool,
    pub can_change: bool,
}

/// Menus that are open, by who looks.
#[derive(Debug, Default)]
pub struct Looking(Mutex<HashMap<u128, Open>>);

#[derive(Clone, Debug)]
struct Open {
    /// Which one it is.
    number: u64,
    wanted: Arc<Wanted>,
    /// What was seen, by slot of the menu.
    seen: Vec<Option<(Spot, Option<Vec<u8>>)>>,
    /// What was put in and has not come yet: its number, the slot of the menu and the items.
    coming: Vec<(u64, usize, Vec<u8>)>,
    /// Whether a click is being carried out.
    is_busy: bool,
}

/// The slots of the menu, row by row; `None` for one that holds nothing.
fn rows(is_ender_chest: bool) -> Vec<Option<(Share, u8)>> {
    if is_ender_chest {
        return (0..27)
            .map(|slot| Some((Share::EnderChest, slot)))
            .collect();
    }
    // As in the inventory of the game: the belt comes last. Then head to feet, and the off hand.
    let main = (9..36).chain(0..9);
    let main = main.map(|slot| Some((Share::InventoryContents, slot)));
    let armour = (0..4).rev().map(|slot| Some((Share::ArmorContents, slot)));
    let rest = std::iter::repeat_n(None, 4);
    main.chain(armour)
        .chain([Some((Share::OffHand, 0))])
        .chain(rest)
        .collect()
}

impl Looking {
    fn get(&self, viewer: u128) -> Option<Open> {
        lock(&self.0).get(&viewer).cloned()
    }

    fn edit<R>(&self, viewer: u128, menu: u64, edit: impl FnOnce(&mut Open) -> R) -> Option<R> {
        let mut all = lock(&self.0);
        let open = all.get_mut(&viewer).filter(|open| open.number == menu);
        open.map(edit)
    }

    fn close(&self, viewer: u128) {
        lock(&self.0).remove(&viewer);
    }

    /// Who looks at the sets of a player, each with the number of the menu.
    fn at(&self, player: u128) -> Vec<(u128, u64)> {
        let all = lock(&self.0);
        let own = all.iter().filter(|(_, open)| open.wanted.player == player);
        own.map(|(viewer, open)| (*viewer, open.number)).collect()
    }
}

impl Players {
    /// Shows sets of somebody to a player.
    pub fn show(&self, viewer: u128, wanted: Wanted) {
        static LAST: AtomicU64 = AtomicU64::new(1);
        let open = Open {
            number: LAST.fetch_add(1, Ordering::Relaxed),
            wanted: Arc::new(wanted),
            seen: Vec::new(),
            coming: Vec::new(),
            is_busy: false,
        };
        self.look(viewer, open.wanted.clone(), move |me, ctx, seen| {
            let open = Open { seen, ..open };
            let result = me.open_menu(ctx, viewer, &open);
            // What was open before is closed by now.
            match result {
                Ok(()) => drop(lock(&me.0.looking.0).insert(viewer, open)),
                Err(why) => trouble::note("the menu of an inventory", &why),
            }
        });
    }

    /// Whether somebody looks at the sets of a player.
    pub(super) fn is_looked_at(&self, player: u128) -> bool {
        !self.0.looking.at(player).is_empty()
    }

    /// Reads what a menu shows and goes on with it on the owner of whoever looks.
    fn look(
        &self,
        viewer: u128,
        wanted: Arc<Wanted>,
        then: impl FnOnce(&Self, &Ctx<'_>, Vec<Option<(Spot, Option<Vec<u8>>)>>) + Send + 'static,
    ) {
        let order = Order::Look {
            of: wanted.of.clone(),
            mode: wanted.mode,
        };
        self.reach(wanted.player, Ask::Do(order), move |me, reply| {
            let all = match reply {
                Ok(Reply::Told(Told::Seen(all))) => all,
                Ok(_) => return,
                Err(failed) => return me.tell_viewer(viewer, failed_line(&wanted.name, failed)),
            };
            let find = |(share, slot)| {
                let mut all = all.iter();
                let own = all.find(|(spot, _)| (spot.share, spot.slot) == (share, slot));
                own.cloned()
            };
            let rows = rows(wanted.is_ender_chest).into_iter();
            let seen: Vec<_> = rows.map(|own| own.and_then(find)).collect();
            me.with_viewer(viewer, move |me, ctx| {
                then(me, ctx, seen);
                Ok(())
            });
        });
    }

    fn with_viewer(
        &self,
        viewer: u128,
        what: impl FnOnce(&Self, &Ctx<'_>) -> Result<()> + Send + 'static,
    ) {
        let me = self.clone();
        let owner = Owner::of_entity(Uuid::from_u128(viewer));
        let asked = scheduler::run_on(owner, 0, move |ctx| what(&me, ctx));
        if let Err(why) = asked {
            trouble::note("the menu of an inventory", &why);
        }
    }

    pub(super) fn tell_viewer(&self, viewer: u128, what: Message) {
        self.0.worlds.tell(Sender::Player(viewer), what);
    }

    fn text_for(&self, viewer: u128, what: &Message) -> Text {
        let texts = self.0.worlds.texts();
        let viewer = Some(Uuid::from_u128(viewer));
        texts.map_or_else(|| Text::plain(""), |texts| texts.text(what, viewer))
    }

    fn open_menu(&self, ctx: &Ctx<'_>, viewer: u128, open: &Open) -> Result<()> {
        let wanted = &open.wanted;
        let title = Message::new(if wanted.is_ender_chest {
            "inventory.menu.ender-chest"
        } else {
            "inventory.menu.title"
        });
        let title = title.arg(wanted.name.clone()).arg(wanted.place.clone());
        let title = self.text_for(viewer, &title);
        let rows = u32::try_from(open.seen.len() / 9).unwrap_or(5);
        let mut menu = Menu::chest(rows, title);
        for (slot, stack) in (0..).zip(self.stacks(viewer, open)?) {
            if let Some(stack) = stack {
                menu = menu.set(slot, stack);
            }
        }
        ctx.player(Uuid::from_u128(viewer)).open(&menu).map(drop)
    }

    /// What lies in the slots of the menu, one after the other.
    fn stacks(&self, viewer: u128, open: &Open) -> Result<Vec<Option<ItemStack>>> {
        let goods = self.goods()?;
        let mut hands = Hands::new(goods);
        let mut all = Vec::with_capacity(open.seen.len());
        for (at, seen) in open.seen.iter().enumerate() {
            let coming = open.coming.iter().find(|(_, slot, _)| *slot == at);
            let coming = coming.map(|(.., goods)| goods);
            let stack = match seen {
                Some((_, item)) => {
                    let item = item.as_ref().or(coming).map(|item| hands.stack(item));
                    item.transpose()?.flatten()
                }
                None => Some(self.nothing(viewer, at, open.wanted.is_ender_chest)?),
            };
            all.push(stack);
        }
        Ok(all)
    }

    /// What stands where nothing can lie.
    fn nothing(&self, viewer: u128, at: usize, is_ender_chest: bool) -> Result<ItemStack> {
        let own = rows(is_ender_chest).get(at).copied().flatten();
        let name = Message::new(if own.is_some() {
            // Nobody touches this share there.
            "inventory.menu.not-kept"
        } else {
            "inventory.menu.end"
        });
        let name = ItemMeta::new().name(self.text_for(viewer, &name));
        ItemStack::of("minecraft:gray_stained_glass_pane", 1)?.with(&name)
    }

    /// Whatever a menu shows is read again, for everybody who looks at this player. What was put in under
    /// this number has come.
    pub(super) fn show_again(&self, player: u128, came: Option<u64>) {
        for (viewer, menu) in self.0.looking.at(player) {
            self.refresh(viewer, menu, came);
        }
    }

    fn refresh(&self, viewer: u128, menu: u64, came: Option<u64>) {
        let Some(open) = self.0.looking.get(viewer) else {
            return;
        };
        self.look(viewer, open.wanted, move |me, ctx, seen| {
            let open = me.0.looking.edit(viewer, menu, |open| {
                open.seen = seen;
                open.coming.retain(|(number, ..)| Some(*number) != came);
                open.clone()
            });
            let shown = open.map(|open| {
                let stacks = me.stacks(viewer, &open)?.into_iter();
                let stacks: Vec<_> = stacks
                    .map(|stack| stack.unwrap_or_else(|| ItemStack::from_handle(0)))
                    .collect();
                let own = ctx.player(Uuid::from_u128(viewer));
                own.menu().set_contents(0, &stacks)
            });
            if let Some(Err(why)) = shown {
                trouble::note("the menu of an inventory", &why);
            }
        });
    }

    /// Somebody has closed whatever menu they had open.
    pub fn closes(&self, player: Uuid) {
        self.0.looking.close(player.to_u128());
    }

    /// Somebody drags items over slots.
    pub fn drags(&self, event: &mut DragEvent<'_>) {
        if let Some(open) = self.0.looking.get(event.player().to_u128()) {
            locked(&open).guard_drag(event);
        }
    }

    /// Somebody clicks into a menu. On their owner.
    pub fn clicks(&self, ctx: &Ctx<'_>, event: &mut ClickEvent<'_>) {
        let viewer = event.player().to_u128();
        let Some(open) = self.0.looking.get(viewer) else {
            return;
        };
        // Nothing the game does itself ever touches a slot of the menu.
        if !locked(&open).guard_click(event) || !open.wanted.can_change || open.is_busy {
            return;
        }
        let Ok(slot) = usize::try_from(event.slot()) else {
            return;
        };
        let (kind, is_half) = (event.click(), event.button() == 1);
        let is_own = slot >= open.seen.len();
        let done = match kind {
            click::PICKUP if !is_own && !event.cursor().is_empty() => {
                self.puts(ctx, viewer, &open, (slot, From::Cursor), is_half)
            }
            click::PICKUP | click::QUICK_MOVE if !is_own => {
                self.takes_out(viewer, &open, slot, is_half && kind == click::PICKUP);
                Ok(())
            }
            click::QUICK_MOVE => self.puts(ctx, viewer, &open, (slot, From::Slot), false),
            _ => Ok(()),
        };
        if let Err(why) = done {
            trouble::note("a click in the menu of an inventory", &why);
            self.tell_viewer(viewer, failed_line(&open.wanted.name, refused(&why)));
        }
    }

    /// An item goes from whoever looks into the set. It leaves them and is owed in one step.
    fn puts(
        &self,
        ctx: &Ctx<'_>,
        viewer: u128,
        open: &Open,
        (slot, from): (usize, From),
        is_one: bool,
    ) -> Result<()> {
        if !self.0.passing.has_room() {
            self.tell_viewer(
                viewer,
                Message::new("inventory.modify.too-many").tone(Tone::Error),
            );
            return Ok(());
        }
        let own = Uuid::from_u128(viewer);
        let menu_slot = u32::try_from(slot).unwrap_or(u32::MAX);
        let stack = match from {
            From::Cursor => ctx.player(own).menu().cursor()?,
            From::Slot => ctx.player(own).menu().slot(menu_slot)?,
        };
        let goods = self.goods()?;
        let Some((count, thing)) = goods.thing(stack)? else {
            return Ok(());
        };
        let Some((spot, at)) = place(open, slot, &thing, goods) else {
            return Ok(());
        };
        let given = if is_one { 1 } else { count };
        let owed = Owed {
            number: number(),
            to: open.wanted.player,
            spot: Some(spot),
            goods: wrap(given, thing.clone(), &mut Hands::new(goods))?,
        };
        let left = match count - given {
            0 => ItemStack::from_handle(0),
            left => goods.make(&thing, left)?,
        };
        let (record, damaged) = data::record(ctx, own)?;
        if damaged.is_some() {
            return Err(Error::msg("the record cannot be read"));
        }
        let mut next = record.clone();
        next.owe(&owed);
        data::put_record(ctx, own, &next)?;
        let gone = match from {
            From::Cursor => ctx.player(own).menu().set_cursor(&left),
            From::Slot => ctx.player(own).menu().set_slot(menu_slot, &left),
        };
        if let Err(why) = gone {
            data::put_record(ctx, own, &record)?;
            return Err(why);
        }
        if let Some(at) = at {
            let note = |open: &mut Open| {
                open.coming.push((owed.number, at, owed.goods.clone()));
            };
            self.0.looking.edit(viewer, open.number, note);
            let shown = goods.make(&thing, given)?;
            let at = u32::try_from(at).unwrap_or(u32::MAX);
            // It is read again as soon as it has come.
            let _ = ctx.player(own).menu().set_slot(at, &shown);
        }
        let me = self.clone();
        scheduler::run_async(move || {
            // Without it the items go on once whoever put them in is back.
            if let Err(why) = me.0.passing.note(viewer) {
                trouble::note("items on their way", &why);
            }
            me.pass(viewer, owed);
        })?;
        Ok(())
    }

    /// An item goes from the set to whoever looks.
    fn takes_out(&self, viewer: u128, open: &Open, slot: usize, is_half: bool) {
        let Some(Some((spot, Some(seen)))) = open.seen.get(slot).cloned() else {
            return;
        };
        let count = self.goods().ok().and_then(|goods| {
            let (count, _) = unwrap(&seen, &mut Hands::new(goods))?;
            Some(count)
        });
        // Nobody knows what the server cannot read, so it stays.
        let Some(count) = count else {
            return self.tell_viewer(viewer, Message::new("inventory.modify.unknown"));
        };
        if !self.0.passing.has_room() {
            self.tell_viewer(
                viewer,
                Message::new("inventory.modify.too-many").tone(Tone::Error),
            );
            return;
        }
        let order = Order::Take {
            from: spot,
            seen,
            count: if is_half { count.div_ceil(2) } else { count },
            number: number(),
            to: viewer,
        };
        let (menu, wanted) = (open.number, Arc::clone(&open.wanted));
        self.0
            .looking
            .edit(viewer, menu, |open| open.is_busy = true);
        let me = self.clone();
        let asked = scheduler::run_async(move || {
            if let Err(why) = me.0.passing.note(wanted.player) {
                me.0.looking.edit(viewer, menu, |open| open.is_busy = false);
                let why = Failed::Refused(why.to_string());
                return me.tell_viewer(viewer, failed_line(&wanted.name, why));
            }
            me.reach(wanted.player, Ask::Do(order), move |me, reply| {
                me.0.looking.edit(viewer, menu, |open| open.is_busy = false);
                match reply {
                    Ok(Reply::Told(Told::Done)) => me.look_at_owed(wanted.player),
                    Ok(_) => {
                        let line = Message::new("inventory.modify.changed");
                        me.tell_viewer(viewer, line.arg(wanted.name.clone()).tone(Tone::Error));
                    }
                    Err(failed) => me.tell_viewer(viewer, failed_line(&wanted.name, failed)),
                }
                me.show_again(wanted.player, None);
            });
        });
        if let Err(why) = asked {
            trouble::note("the menu of an inventory", &why);
        }
    }
}

/// Where an item comes from that goes into the set.
#[derive(Clone, Copy)]
enum From {
    Cursor,
    Slot,
}

/// Where in the set an item goes, and in which slot of the menu it is seen until it has come.
fn place(open: &Open, slot: usize, thing: &Thing, goods: &Goods) -> Option<(Spot, Option<usize>)> {
    let mut hands = Hands::new(goods);
    let is_free = |at: usize| !open.coming.iter().any(|(_, slot, _)| *slot == at);
    if let Some(own) = open.seen.get(slot) {
        let (spot, there) = own.as_ref()?;
        let Some(there) = there else {
            return is_free(slot).then_some((*spot, Some(slot)));
        };
        // On top of its own kind, as far as it goes, and never in exchange.
        let (_, there) = unwrap(there, &mut hands)?;
        return there.is_same(thing).then_some((*spot, None));
    }
    let usual = if open.wanted.is_ender_chest {
        Share::EnderChest
    } else {
        Share::InventoryContents
    };
    let own = open.seen.iter().enumerate();
    let own = own.filter_map(|(at, own)| own.as_ref().map(|own| (at, own)));
    let mut own = own.filter(|(_, (spot, _))| spot.share == usual);
    let first = own
        .clone()
        .find(|(at, (_, item))| item.is_none() && is_free(*at));
    if let Some((at, (spot, _))) = first {
        return Some((*spot, Some(at)));
    }
    let (_, (spot, _)) = own.next()?;
    // Beside its own kind, if there is room. What finds none is kept with the set.
    Some((
        Spot {
            slot: u8::MAX,
            ..*spot
        },
        None,
    ))
}

/// The slots of the menu itself.
fn locked(open: &Open) -> LockedSlots {
    LockedSlots::top(u32::try_from(open.seen.len()).unwrap_or(54))
}

fn refused(why: &Error) -> Failed {
    Failed::Refused(why.to_string())
}

/// Why nothing comes of something with a player.
pub fn failed_line(name: &Message, failed: Failed) -> Message {
    match failed {
        Failed::Unknown => Message::new("inventory.never-here").arg(name.clone()),
        Failed::Busy | Failed::Over => Message::new("inventory.busy").arg(name.clone()),
        Failed::Refused(why) => {
            let line = Message::new("inventory.not-changed").arg(name.clone());
            line.arg(Message::text(why))
        }
    }
    .tone(Tone::Error)
}

/// Items of the server without a player.
#[derive(Debug)]
pub struct Hands<'a> {
    goods: &'a Goods,
    closet: Closet,
}

impl<'a> Hands<'a> {
    pub fn new(goods: &'a Goods) -> Self {
        let closet = Closet::default();
        Self { goods, closet }
    }

    /// An item from its stored form. One the server does not know is not shown.
    fn stack(&mut self, item: &[u8]) -> Result<Option<ItemStack>> {
        let goods = self.goods;
        let found = unwrap(item, self);
        found
            .map(|(count, thing)| goods.make(&thing, count))
            .transpose()
    }
}

impl soulworlds_core::carried::Stacks for Hands<'_> {
    type Stack = Thing;
    type Error = Error;

    fn version(&self) -> i32 {
        self.goods.version()
    }

    fn form(&mut self, stack: &Thing) -> Result<soulworlds_core::carried::Form> {
        self.goods.form(stack, &mut self.closet)
    }

    fn stack(&mut self, version: i32, form: &soulworlds_core::carried::Form) -> Option<Thing> {
        self.goods.stack(version, form, &mut self.closet)
    }

    fn most(&self, stack: &Thing) -> u32 {
        self.goods.most(stack)
    }

    fn is_same(&self, one: &Thing, other: &Thing) -> bool {
        one.is_same(other)
    }
}
