//! A player in the game as the core sees one: everything that can belong to a set is read and written
//! here.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use soulkit_server::sdk::abi::entities::{EffectSpec, prop};
use soulkit_server::sdk::abi::inventories::{Holder, SlotContent, holder};
use soulkit_server::sdk::abi::{self, BlockPos, item_stack};
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulkit_server::sdk::{
    Ctx, DataVersion, Error, ItemStack, Key, Result, Uuid, Value as Property, WorldHandle, raw,
    registry_entries,
};
use soulworlds_core::carried::{
    Body, Effect, Form, Item, Outfit, Record, Stacks, Stored, Value, Worn, slots,
};
use soulworlds_core::group::{Mode, Share, Shares};

use super::closet::{Closet, Piece};
use super::data;

/// The slots of the inventory, the armour from the feet up and the off hand, in one row.
const SLOTS: usize = 41;
/// Where the pointer and the crafting grid begin in the server's stamps, and the ender chest.
const HANDS: usize = 41;
const CHEST: usize = 46;
const STAMPS: usize = 73;
/// What the server calls the pointer and the own crafting grid.
const HAND_SLOTS: [&str; 5] = [
    "player.cursor",
    "player.crafting.0",
    "player.crafting.1",
    "player.crafting.2",
    "player.crafting.3",
];

/// The numbers a player has but for health, by the property of the server. Those that limit each other
/// are written together, what limits another one first.
const NUMBERS: &[&[(Share, u32)]] = &[
    &[
        (Share::MaximumAir, prop::MAX_AIR),
        (Share::RemainingAir, prop::AIR),
    ],
    &[(Share::FallDistance, prop::FALL_DISTANCE)],
    &[(Share::FireTicks, prop::FIRE_TICKS)],
    &[
        (Share::FoodLevel, prop::PLAYER_FOOD),
        (Share::Saturation, prop::PLAYER_SATURATION),
        (Share::Exhaustion, prop::PLAYER_EXHAUSTION),
    ],
    &[
        (Share::Lvl, prop::PLAYER_XP_LEVEL),
        (Share::Xp, prop::PLAYER_XP_PROGRESS),
        (Share::TotalXp, prop::PLAYER_XP_TOTAL),
    ],
];

/// The rows of slots by share: where each begins and how long it is.
const ROWS: [(Share, usize, usize); 3] = [
    (Share::InventoryContents, 0, 36),
    (Share::ArmorContents, 36, 4),
    (Share::OffHand, 40, 1),
];

/// Every item the server knows.
#[derive(Debug)]
pub struct Goods {
    /// The version of its data.
    version: i32,
    /// By the server's number.
    names: Vec<Arc<str>>,
    numbers: HashMap<Arc<str>, u32>,
    /// The stamp of an empty slot, for those that are read one by one, once it is known.
    empty: [AtomicU64; STAMPS - HANDS],
}

impl Goods {
    /// Asks the server.
    pub fn new() -> Result<Self> {
        let names = registry_entries("minecraft:item")?;
        let names: Vec<Arc<str>> = names.into_iter().map(Into::into).collect();
        let numbers = names.iter().cloned().zip(0..).collect();
        Ok(Self {
            version: DataVersion::current()?.0,
            names,
            numbers,
            empty: std::array::from_fn(|_| AtomicU64::new(0)),
        })
    }

    /// Makes an item from its stored form; `None` for one there is not now.
    pub fn read(&self, version: i32, form: &[u8]) -> Option<ItemStack> {
        let read = if version == self.version {
            ItemStack::from_nbt(form)
        } else {
            DataVersion(version).item(form)
        };
        read.ok().filter(|stack| !stack.is_empty())
    }

    /// Makes an item that is stored ready beforehand.
    pub fn unpack(&self, item: &Stored, closet: &mut Closet) {
        if let Form::Whole(form) = &item.form
            && self.is_current(item.version)
            && closet.formed(form).is_none()
            && let Some(stack) = self.read(item.version, form)
            && let Ok(piece) = Piece::read(stack, Some(Arc::clone(form)))
        {
            closet.keep(&Arc::new(piece));
        }
    }

    /// Whether there is an item with this id.
    pub fn has(&self, id: &str) -> bool {
        self.numbers.contains_key(id)
    }

    /// Whether what is stored in this version needs no change.
    pub const fn is_current(&self, version: i32) -> bool {
        self.version == version
    }

    /// The version of the server's data.
    pub const fn version(&self) -> i32 {
        self.version
    }

    /// How an item is stored.
    pub fn form(&self, stack: &Thing, closet: &mut Closet) -> Result<Form> {
        match stack {
            Thing::Plain(kind) => {
                let name = self.names.get(*kind as usize);
                let name = name.ok_or_else(|| Error::msg("an item without a name"))?;
                Ok(Form::Plain(Arc::clone(name)))
            }
            Thing::Whole(piece) => {
                let form = piece.form()?;
                closet.keep(piece);
                Ok(Form::Whole(form))
            }
        }
    }

    /// The way back.
    pub fn stack(&self, version: i32, form: &Form, closet: &mut Closet) -> Option<Thing> {
        let form: Arc<[u8]> = match form {
            Form::Plain(name) if self.is_current(version) => {
                return self.numbers.get(name).copied().map(Thing::Plain);
            }
            // It may have another name now.
            Form::Plain(name) => {
                let mut one = Compound::new();
                one.insert("id", Nbt::String(name.to_string()));
                one.insert("count", Nbt::Int(1));
                let form = one.to_bytes();
                let stack = self.read(version, &form)?;
                let name = stack.kind().ok()?.name().ok()?;
                return self.numbers.get(&*name).copied().map(Thing::Plain);
            }
            Form::Whole(form) => Arc::clone(form),
        };
        let is_current = self.is_current(version);
        if is_current && let Some(piece) = closet.formed(&form) {
            return Some(Thing::Whole(piece));
        }
        let stack = self.read(version, &form)?;
        let piece = Arc::new(Piece::read(stack, is_current.then_some(form)).ok()?);
        closet.keep(&piece);
        Some(Thing::Whole(piece))
    }

    /// How many of it fit into a slot.
    pub fn most(&self, stack: &Thing) -> u32 {
        let most = |stack: &ItemStack| {
            let most = stack.component("minecraft:max_stack_size").ok()?;
            most.parse().ok()
        };
        let most = match stack {
            Thing::Plain(_) => self.make(stack, 1).ok().as_ref().and_then(most),
            Thing::Whole(piece) => most(&piece.stack),
        };
        most.unwrap_or(1)
    }

    /// An item of the server with this number.
    pub fn make(&self, stack: &Thing, count: u32) -> Result<ItemStack> {
        match stack {
            Thing::Plain(kind) => {
                let name = self.names.get(*kind as usize);
                ItemStack::of(name.map_or("", |name| name), count)
            }
            Thing::Whole(piece) => {
                let stack = piece.stack.try_clone()?;
                stack.set_count(count)?;
                Ok(stack)
            }
        }
    }

    /// The way back, with how many there are; `None` for no item.
    pub fn thing(&self, stack: ItemStack) -> Result<Option<(u32, Thing)>> {
        if stack.is_empty() {
            return Ok(None);
        }
        let (count, kind) = (stack.count()?, stack.kind()?.name()?);
        // So that it can lie with others of its kind.
        let is_plain = ItemStack::of(&kind, 1)?.same(&stack)?;
        let number = self.numbers.get(&*kind).filter(|_| is_plain);
        let thing = match number {
            Some(number) => Thing::Plain(*number),
            None => Thing::Whole(Arc::new(Piece::new(stack, count))),
        };
        Ok(Some((count, thing)))
    }
}

/// An item without its number.
#[derive(Clone, Debug)]
pub enum Thing {
    /// One of a kind, by the server's number.
    Plain(u32),
    /// One that has more to it.
    Whole(Arc<Piece>),
}

impl Thing {
    /// Whether both can lie in one slot.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Plain(one), Self::Plain(other)) => one == other,
            (Self::Whole(one), Self::Whole(other)) => {
                Arc::ptr_eq(one, other) || one.stack.same(&other.stack).unwrap_or(false)
            }
            _ => false,
        }
    }
}

/// The numbers a player has at the moment.
#[derive(Clone, Debug)]
pub struct Numbers(Vec<Property>);

impl Numbers {
    /// Those that no share is about come first.
    fn asked() -> impl Iterator<Item = (Option<Share>, u32)> {
        let numbers = NUMBERS.iter().copied().flatten();
        let numbers = numbers.map(|(share, prop)| (Some(*share), *prop));
        [
            (None, prop::PLAYER_GAME_MODE),
            (Some(Share::HitPoints), prop::HEALTH),
        ]
        .into_iter()
        .chain(numbers)
    }

    /// Reads them in one call.
    pub fn read(ctx: &Ctx<'_>, player: Uuid) -> Result<Self> {
        let props: Vec<_> = Self::asked().map(|(_, prop)| prop).collect();
        Ok(Self(ctx.entity(player).get_many(&props)?))
    }

    /// The game mode.
    pub fn mode(&self) -> Mode {
        let mode = match self.0.first() {
            Some(Property::Int(mode)) => u8::try_from(*mode).ok(),
            _ => None,
        };
        Mode(mode.unwrap_or(0))
    }

    /// Whether they have died and are not back yet.
    pub fn is_dead(&self) -> bool {
        self.0.get(1).is_some_and(|health| number(health) <= 0.0)
    }

    fn of(&self, shares: Shares) -> impl Iterator<Item = (Share, f64)> {
        let all = Self::asked().zip(&self.0);
        all.filter_map(move |((share, _), value)| {
            let share = share.filter(|share| shares.has(*share))?;
            Some((share, number(value)))
        })
    }
}

/// A player in the game, on their owner.
#[derive(Debug)]
pub struct Wearer<'a, 'c> {
    pub ctx: &'a Ctx<'c>,
    pub player: Uuid,
    pub goods: &'a Goods,
    pub closet: &'a mut Closet,
    /// The server's stamps, once they were asked for.
    stamps: Option<[u64; STAMPS]>,
    numbers: Numbers,
    /// Whether something was written since they were read.
    is_stale: bool,
    /// Which slots that are read one by one are known to be empty.
    empty: [bool; STAMPS],
    /// Plain items that were put into such slots.
    laid: Vec<(usize, Arc<Piece>)>,
    /// What was read last, as long as nothing was written.
    had: Worn<Thing>,
    /// The record as it was noted last.
    pub noted: Option<Record>,
}

impl<'a, 'c> Wearer<'a, 'c> {
    /// A player, with what is known about their items.
    pub const fn new(
        (ctx, player): (&'a Ctx<'c>, Uuid),
        goods: &'a Goods,
        closet: &'a mut Closet,
        numbers: Numbers,
    ) -> Self {
        Self {
            ctx,
            player,
            goods,
            closet,
            stamps: None,
            numbers,
            is_stale: false,
            empty: [false; STAMPS],
            laid: Vec::new(),
            had: Vec::new(),
            noted: None,
        }
    }

    /// Their game mode.
    pub fn mode(&self) -> Mode {
        self.numbers.mode()
    }

    fn holder(&self) -> Holder {
        Holder {
            size: abi::size_of::<Holder>(),
            kind: holder::ENTITY,
            entity: self.player,
            pos: BlockPos { x: 0, y: 0, z: 0 },
            world: WorldHandle {
                index: 0,
                generation: 0,
            },
            container: 0,
        }
    }

    fn stamps(&mut self) -> Result<[u64; STAMPS]> {
        if let Some(stamps) = self.stamps {
            return Ok(stamps);
        }
        let mut stamps = [0; STAMPS];
        raw::inventories::player_stamps(self.ctx, self.player, &mut stamps)?;
        self.stamps = Some(stamps);
        Ok(stamps)
    }

    /// An item out of a slot that has more to it than kind and number.
    fn whole(&mut self, stack: ItemStack, count: u32, slot: usize) -> Result<Thing> {
        let stamp = self.stamps()?[slot];
        let piece = self.closet.stamped(stamp).unwrap_or_else(|| {
            let piece = Arc::new(Piece::new(stack, count));
            self.closet.stamp(stamp, &piece);
            piece
        });
        Ok(Thing::Whole(piece))
    }

    /// An item out of a slot that is read alone.
    fn single(&mut self, name: &str, slot: usize) -> Result<Option<(u32, Thing)>> {
        let stamp = self.stamps()?[slot];
        let empty = self.goods.empty.get(slot - HANDS);
        // 0: the server has none at the moment.
        if stamp != 0 && empty.is_some_and(|empty| empty.load(Ordering::Relaxed) == stamp) {
            return Ok(None);
        }
        let piece = if let Some(piece) = self.closet.stamped(stamp) {
            piece
        } else {
            let stack = self.ctx.entity(self.player).slot(name)?;
            if stack.is_empty() {
                if let Some(empty) = empty {
                    empty.store(stamp, Ordering::Relaxed);
                }
                return Ok(None);
            }
            let (count, kind) = (stack.count()?, stack.kind()?.name()?);
            // So that it can lie with others of its kind.
            let is_plain = ItemStack::of(&kind, 1)?.same(&stack)?;
            let number = self.goods.numbers.get(&*kind).filter(|_| is_plain);
            let piece = Arc::new(match number {
                Some(number) => Piece::plain(stack, count, *number),
                None => Piece::new(stack, count),
            });
            self.closet.stamp(stamp, &piece);
            piece
        };
        let count = piece.count;
        let thing = piece.plain.map_or(Thing::Whole(piece), Thing::Plain);
        Ok(Some((count, thing)))
    }

    fn singles(
        &mut self,
        names: impl IntoIterator<Item = impl AsRef<str>>,
        first: usize,
    ) -> Result<Vec<Item<Thing>>> {
        let mut items = Vec::new();
        for (slot, name) in (0..).zip(names) {
            let at = first + usize::from(slot);
            match self.single(name.as_ref(), at)? {
                Some((count, stack)) => items.push(Item { slot, count, stack }),
                None => self.empty[at] = true,
            }
        }
        Ok(items)
    }

    /// Reads the row of slots with these shares.
    fn rows(&mut self, shares: Shares) -> Result<Worn<Thing>> {
        let mut worn = Vec::new();
        let mut row = [EMPTY; SLOTS];
        let holder = self.holder();
        raw::inventories::slot_contents(self.ctx, &holder, 0, &mut row)?;
        // First of all, so that every one is let go again.
        let stacks = row.map(|slot| {
            (slot.stack != item_stack::EMPTY).then(|| ItemStack::from_handle(slot.stack))
        });
        let mut found = Vec::new();
        for (at, (content, stack)) in row.iter().zip(stacks).enumerate() {
            let count = u32::try_from(content.count).unwrap_or(0);
            let one = match stack {
                Some(stack) => Some((count, self.whole(stack, count, at)?)),
                None if content.item == 0 => None,
                None => (count > 0).then_some((count, Thing::Plain(content.item))),
            };
            found.push(one);
        }
        for (share, first, length) in ROWS.into_iter().filter(|row| shares.has(row.0)) {
            let own = found.iter().skip(first).take(length);
            let items = (0..).zip(own).filter_map(|(slot, one)| {
                let (count, stack) = one.clone()?;
                Some(Item { slot, count, stack })
            });
            worn.push((share, Value::Items(items.collect())));
        }
        Ok(worn)
    }

    /// The items in the inventory that are more than a kind and a number.
    pub fn pieces(&mut self) -> Result<Vec<Arc<Piece>>> {
        let shares = ROWS.map(|(share, ..)| share);
        let worn = self.rows(Shares::of(&shares))?;
        let items = worn.into_iter().filter_map(|(_, value)| match value {
            Value::Items(items) => Some(items),
            _ => None,
        });
        let pieces = items.flatten().filter_map(|item| match item.stack {
            Thing::Whole(piece) => Some(piece),
            Thing::Plain(_) => None,
        });
        Ok(pieces.collect())
    }

    fn effects(&self) -> Result<Value<Thing>> {
        let one = self.ctx.entity(self.player);
        let mut all = Vec::new();
        for effect in one.effects()? {
            all.push(Effect {
                id: Key::from_raw(effect.effect).name()?.into(),
                amplifier: effect.amplifier,
                duration: effect.duration_ticks,
                flags: effect.flags,
            });
        }
        let more = number(&one.get(prop::ABSORPTION)?);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the game has no more of it"
        )]
        Ok(Value::Effects(all, more as f32))
    }

    fn put_effects(&self, all: &[Effect], more: f32) -> Result<()> {
        let one = self.ctx.entity(self.player);
        one.remove_effect(Key::from_raw(abi::key::NONE))?;
        // One that is hidden comes before the one that hides it.
        for effect in all.iter().rev() {
            // There may be none of this name any more.
            let Ok(key) = Key::of(&effect.id) else {
                continue;
            };
            let spec = EffectSpec {
                size: abi::size_of::<EffectSpec>(),
                effect: key.raw(),
                duration_ticks: effect.duration,
                amplifier: effect.amplifier,
                flags: effect.flags,
            };
            raw::entities::add_effect(self.ctx, self.player, &spec)?;
        }
        one.set(prop::ABSORPTION, &Property::Float(more.into()))
    }

    /// A slot with an item for the server. The stack stays ours.
    fn content(item: &Item<Thing>) -> SlotContent {
        let count = i32::try_from(item.count).unwrap_or(i32::MAX);
        match &item.stack {
            Thing::Plain(kind) => SlotContent {
                item: *kind,
                count,
                stack: item_stack::EMPTY,
            },
            Thing::Whole(piece) => SlotContent {
                item: 0,
                count,
                stack: piece.stack.handle(),
            },
        }
    }

    fn put_rows(&self, worn: &Worn<Thing>) -> Result<()> {
        let holder = self.holder();
        let mut row = [EMPTY; SLOTS];
        let mut is_ours = [false; SLOTS];
        // Those with another number than their piece, which lives until they are written.
        let mut own = Vec::new();
        for (share, first, length) in ROWS {
            let items = worn.iter().find(|(own, _)| *own == share);
            let Some((_, Value::Items(items))) = items else {
                continue;
            };
            is_ours[first..first + length].fill(true);
            for item in items {
                let mut content = Self::content(item);
                if let Thing::Whole(piece) = &item.stack
                    && piece.count != item.count
                {
                    let stack = piece.stack.try_clone()?;
                    stack.set_count(item.count)?;
                    content.stack = stack.handle();
                    own.push(stack);
                }
                row[first + usize::from(item.slot).min(length - 1)] = content;
            }
        }
        // Slots that lie side by side go in one call.
        let mut first = 0;
        for part in is_ours.chunk_by(|one, next| one == next) {
            let own = first..first + part.len();
            if part.first() == Some(&true) {
                let from = u32::try_from(first).unwrap_or(0);
                raw::inventories::set_slot_contents(self.ctx, &holder, from, &row[own])?;
            }
            first += part.len();
        }
        Ok(())
    }

    /// Fills slots that are written one by one. Those that are empty and stay so are left out.
    fn put_singles(
        &mut self,
        names: impl IntoIterator<Item = impl AsRef<str>>,
        first: usize,
        items: &[Item<Thing>],
    ) -> Result<()> {
        let one = self.ctx.entity(self.player);
        for (slot, name) in (0u8..).zip(names) {
            let name = name.as_ref();
            let is_empty = &mut self.empty[first + usize::from(slot)];
            let Some(item) = items.iter().find(|item| item.slot == slot) else {
                if !*is_empty {
                    one.set_slot(name, &ItemStack::from_handle(item_stack::EMPTY))?;
                }
                *is_empty = true;
                continue;
            };
            *is_empty = false;
            match &item.stack {
                Thing::Plain(kind) => {
                    let own = self.goods.names.get(*kind as usize);
                    let stack = ItemStack::of(own.map_or("", |own| own), item.count)?;
                    one.set_slot(name, &stack)?;
                    let piece = Arc::new(Piece::plain(stack, item.count, *kind));
                    self.laid.push((first + usize::from(slot), piece));
                }
                Thing::Whole(piece) if piece.count == item.count => {
                    one.set_slot(name, &piece.stack)?;
                }
                Thing::Whole(piece) => {
                    let stack = piece.stack.try_clone()?;
                    stack.set_count(item.count)?;
                    one.set_slot(name, &stack)?;
                }
            }
        }
        Ok(())
    }

    /// Notes under which stamps the server has what lies in the slots now.
    fn stamp_all(&mut self, worn: &Worn<Thing>) -> Result<()> {
        self.stamps = None;
        let is_whole = |item: &Item<Thing>| matches!(item.stack, Thing::Whole(_));
        let has_whole = worn.iter().any(|(_, value)| {
            let Value::Items(items) = value else {
                return false;
            };
            items.iter().any(is_whole)
        });
        let laid = std::mem::take(&mut self.laid);
        if !has_whole && laid.is_empty() {
            return Ok(());
        }
        let stamps = self.stamps()?;
        let mut used = Vec::new();
        for (slot, piece) in laid {
            self.closet
                .stamp(stamps.get(slot).copied().unwrap_or(0), &piece);
            used.push(piece);
        }
        for (share, value) in worn {
            let first = match ROWS.iter().find(|(own, ..)| own == share) {
                Some((_, first, _)) => *first,
                None => CHEST,
            };
            let Value::Items(items) = value else {
                continue;
            };
            for item in items {
                if let Thing::Whole(piece) = &item.stack {
                    let slot = first + usize::from(item.slot);
                    let stamp = stamps.get(slot).copied().unwrap_or(0);
                    // The stamp also stands for how many there are.
                    if piece.count == item.count {
                        self.closet.stamp(stamp, piece);
                    }
                    used.push(Arc::clone(piece));
                }
            }
        }
        self.closet.tidy(used);
        Ok(())
    }
}

/// Whether both are the same, unless they are items.
fn is_alike(one: &Value<Thing>, other: &Value<Thing>) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => one.to_bits() == other.to_bits(),
        (Value::Effects(one, more), Value::Effects(other, also)) => {
            one == other && more.to_bits() == also.to_bits()
        }
        _ => false,
    }
}

const EMPTY: SlotContent = SlotContent {
    item: 0,
    count: 0,
    stack: item_stack::EMPTY,
};

fn chest_slots() -> impl Iterator<Item = String> {
    (0..STAMPS - CHEST).map(|slot| format!("enderchest.{slot}"))
}

fn number(value: &Property) -> f64 {
    match value {
        Property::Float(number) => *number,
        #[allow(clippy::cast_precision_loss, reason = "ticks and levels are small")]
        Property::Int(number) => *number as f64,
        _ => 0.0,
    }
}

impl Stacks for Wearer<'_, '_> {
    type Stack = Thing;
    type Error = Error;

    fn version(&self) -> i32 {
        self.goods.version
    }

    fn form(&mut self, stack: &Thing) -> Result<Form> {
        self.goods.form(stack, self.closet)
    }

    fn stack(&mut self, version: i32, form: &Form) -> Option<Thing> {
        self.goods.stack(version, form, self.closet)
    }

    fn most(&self, stack: &Thing) -> u32 {
        self.goods.most(stack)
    }

    fn is_same(&self, one: &Thing, other: &Thing) -> bool {
        one.is_same(other)
    }
}

impl Body for Wearer<'_, '_> {
    fn close(&mut self) -> Result<Vec<Item<Thing>>> {
        let hands = self.singles(HAND_SLOTS, HANDS)?;
        // Else the server would put them into the inventory, or drop them if that is full.
        let cleared = if hands.is_empty() {
            Ok(())
        } else {
            self.put_singles(HAND_SLOTS, HANDS, &[])
        };
        let closed = cleared.and_then(|()| self.ctx.player(self.player).close_menu());
        // What the menu has given back is somewhere else now.
        self.stamps = None;
        if let Err(why) = closed {
            self.put_singles(HAND_SLOTS, HANDS, &hands)?;
            return Err(why);
        }
        Ok(hands)
    }

    fn read(&mut self, shares: Shares) -> Result<Worn<Thing>> {
        if std::mem::take(&mut self.is_stale) {
            self.numbers = Numbers::read(self.ctx, self.player)?;
        }
        let mut worn = Vec::new();
        if ROWS.iter().any(|(share, ..)| shares.has(*share)) {
            worn = self.rows(shares)?;
        }
        if shares.has(Share::EnderChest) {
            let items = self.singles(chest_slots(), CHEST)?;
            worn.push((Share::EnderChest, Value::Items(items)));
        }
        let numbers = self.numbers.of(shares);
        worn.extend(numbers.map(|(share, number)| (share, Value::Number(number))));
        let one = self.ctx.entity(self.player);
        if shares.has(Share::MaxHitPoints) {
            let most = one.attribute(Key::of(MOST_HEALTH)?)?.base;
            worn.push((Share::MaxHitPoints, Value::Number(most)));
        }
        if shares.has(Share::PotionEffects) {
            worn.push((Share::PotionEffects, self.effects()?));
        }
        let others = worn.iter().filter(|(share, _)| slots(*share).is_none());
        self.had = others.cloned().collect();
        Ok(worn)
    }

    fn write(&mut self, new: &Outfit<Thing>) -> Result<()> {
        let one = self.ctx.entity(self.player);
        self.is_stale = true;
        // Once something was written nobody knows what is there.
        let had = std::mem::take(&mut self.had);
        let of = |share: Share| {
            let own = new.worn.iter().find(|(own, _)| *own == share);
            own.map(|(_, value)| value)
        };
        let stays = |share: Share| {
            let had = had.iter().find(|(own, _)| *own == share);
            let pair = had.map(|(_, had)| had).zip(of(share));
            pair.is_some_and(|(had, new)| is_alike(had, new))
        };
        if let Some(Value::Number(most)) = of(Share::MaxHitPoints)
            && !stays(Share::MaxHitPoints)
        {
            one.set_attribute_base(Key::of(MOST_HEALTH)?, *most)?;
        }
        self.put_rows(&new.worn)?;
        if let Some(hands) = &new.hands {
            self.put_singles(HAND_SLOTS, HANDS, hands)?;
        }
        if let Some(Value::Items(items)) = of(Share::EnderChest) {
            self.put_singles(chest_slots(), CHEST, items)?;
        }
        if let Some(Value::Effects(all, more)) = of(Share::PotionEffects)
            && !stays(Share::PotionEffects)
        {
            self.put_effects(all, *more)?;
        }
        for numbers in NUMBERS {
            if numbers.iter().all(|(share, _)| stays(*share)) {
                continue;
            }
            for (share, prop) in *numbers {
                if let Some(Value::Number(number)) = of(*share) {
                    one.set(*prop, &Property::Float(*number))?;
                }
            }
        }
        // Everything above can have lowered it.
        if let Some(Value::Number(health)) = of(Share::HitPoints) {
            // Nobody comes back dead.
            let health = if *health > 0.0 { *health } else { 20.0 };
            one.set(prop::HEALTH, &Property::Float(health))?;
        }
        if let Some(point) = &new.point {
            data::put_point(self.ctx, self.player, point.as_ref())?;
        }
        self.stamp_all(&new.worn)
    }

    fn note(&mut self, record: &Record) -> Result<()> {
        data::put_record(self.ctx, self.player, record)?;
        self.noted = Some(record.clone());
        Ok(())
    }
}

/// The attribute that says how much health somebody can have.
pub const MOST_HEALTH: &str = "minecraft:max_health";
