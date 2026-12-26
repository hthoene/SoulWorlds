//! A player who is not in the game, as the core sees one: the data the server has saved. All changes are
//! made here first and go to the server in one go, so nothing can stop halfway.

use std::sync::Arc;

use soulkit_server::sdk::abi::entities::effect_flag;
use soulkit_server::sdk::nbt::{Compound, Nbt};
use soulkit_server::sdk::{Error, Result};
use soulworlds_core::carried::{
    Body, Effect, Form, Item, Outfit, Point, Record, Stacks, Value, Worn,
};
use soulworlds_core::group::{Mode, Share, Shares};

use super::closet::{Closet, Piece};
use super::data;
use super::outfit::{Goods, MOST_HEALTH, Thing};

/// The slots of the armour from the feet up, and that of the off hand.
const ARMOUR: [&str; 4] = ["feet", "legs", "chest", "head"];
const OFF_HAND: &str = "offhand";

/// How the server saves a number.
#[derive(Clone, Copy)]
enum As {
    Short,
    Whole,
    Float,
    Double,
}

const NUMBERS: &[(Share, &str, As)] = &[
    (Share::HitPoints, HEALTH, As::Float),
    (Share::RemainingAir, "Air", As::Short),
    (Share::MaximumAir, "Bukkit.MaxAirSupply", As::Whole),
    (Share::FallDistance, "fall_distance", As::Double),
    (Share::FireTicks, "Fire", As::Short),
    (Share::FoodLevel, "foodLevel", As::Whole),
    (Share::Saturation, "foodSaturationLevel", As::Float),
    (Share::Exhaustion, "foodExhaustionLevel", As::Float),
    (Share::Xp, "XpP", As::Float),
    (Share::Lvl, "XpLevel", As::Whole),
    (Share::TotalXp, "XpTotal", As::Whole),
];
const HEALTH: &str = "Health";
const EFFECTS: &str = "active_effects";
const EXTRA_HEALTH: &str = "AbsorptionAmount";
const ATTRIBUTES: &str = "attributes";

/// Saved data of a player who is away.
#[derive(Debug)]
pub struct Saved<'a> {
    goods: &'a Goods,
    closet: Closet,
    data: Compound,
    /// What has changed, for the server.
    new: Compound,
}

impl<'a> Saved<'a> {
    pub fn new(data: Compound, goods: &'a Goods) -> Self {
        Self {
            goods,
            closet: Closet::default(),
            data,
            new: Compound::new(),
        }
    }

    /// The game mode.
    pub fn mode(&self) -> Mode {
        let mode = self.data.get("playerGameType").and_then(Nbt::as_i64);
        Mode(mode.and_then(|mode| u8::try_from(mode).ok()).unwrap_or(0))
    }

    /// What has changed, if anything has.
    pub fn changed(&self) -> Option<Vec<u8>> {
        (!self.new.is_empty()).then(|| self.new.to_bytes())
    }

    fn set(&mut self, name: &str, value: Nbt) {
        self.data.insert(name, value.clone());
        self.new.insert(name, value);
    }

    fn number(&self, share: Share) -> Option<f64> {
        let (_, name, _) = NUMBERS.iter().find(|(own, ..)| *own == share)?;
        self.data.get(name)?.as_f64()
    }

    fn item(&mut self, slot: u8, from: &Compound) -> Result<Option<Item<Thing>>> {
        let Some(id) = from.get("id").and_then(Nbt::as_str) else {
            return Ok(None);
        };
        let count = from.get("count").map_or(Some(1), Nbt::as_i64);
        let count = count.and_then(|count| u32::try_from(count).ok());
        let count = count.unwrap_or(0);
        if count == 0 {
            return Ok(None);
        }
        let more = from.get("components").and_then(Nbt::as_compound);
        let stack = if more.is_none_or(Compound::is_empty) {
            let form = Form::Plain(id.into());
            self.stack(self.goods.version(), &form)
        } else {
            let mut form = from.clone();
            form.remove("Slot");
            let stack = self.goods.read(self.goods.version(), &form.to_bytes());
            let piece = stack.map(|stack| Piece::read(stack, None)).transpose()?;
            piece.map(|piece| Thing::Whole(Arc::new(piece)))
        };
        // Never leave out what the server may know another day.
        let stack = stack.ok_or_else(|| Error::msg(format!("the item {id} cannot be read")))?;
        Ok(Some(Item { slot, count, stack }))
    }

    /// Reads a list of items with their slots.
    fn list(&mut self, name: &str, slots: u8) -> Result<Vec<Item<Thing>>> {
        let list = self.data.get(name).and_then(Nbt::as_list);
        let mut items = Vec::new();
        for one in list.unwrap_or_default().to_vec() {
            if let Nbt::Compound(one) = &one
                && let Some(slot) = slot_of(one).filter(|slot| *slot < slots)
            {
                items.extend(self.item(slot, one)?);
            }
        }
        Ok(items)
    }

    fn put_list(&mut self, name: &str, slots: u8, items: &[Item<Thing>]) -> Result<()> {
        let list = self.data.get(name).and_then(Nbt::as_list);
        // What lies somewhere else is not ours.
        let is_other = |one: &&Nbt| {
            let slot = one.as_compound().and_then(slot_of);
            slot.is_none_or(|slot| slot >= slots)
        };
        let mut all: Vec<_> = list
            .unwrap_or_default()
            .iter()
            .filter(is_other)
            .cloned()
            .collect();
        for item in items {
            let mut form = self.form_of(item)?;
            form.insert("Slot", Nbt::Byte(item.slot.cast_signed()));
            all.push(Nbt::Compound(form));
        }
        self.set(name, Nbt::List(all));
        Ok(())
    }

    fn equipment(&mut self, slots: &[&str]) -> Result<Vec<Item<Thing>>> {
        let all = self.data.get("equipment").and_then(Nbt::as_compound);
        let all = all.cloned().unwrap_or_default();
        let mut items = Vec::new();
        for (slot, name) in (0..).zip(slots) {
            if let Some(one) = all.get(name).and_then(Nbt::as_compound) {
                items.extend(self.item(slot, one)?);
            }
        }
        Ok(items)
    }

    fn put_equipment(&mut self, slots: &[&str], items: &[Item<Thing>]) -> Result<()> {
        let all = self.data.get("equipment").and_then(Nbt::as_compound);
        let mut all = all.cloned().unwrap_or_default();
        for (slot, name) in (0..).zip(slots) {
            all.remove(name);
            if let Some(item) = items.iter().find(|item| item.slot == slot) {
                all.insert(*name, self.form_of(item)?);
            }
        }
        self.set("equipment", Nbt::Compound(all));
        Ok(())
    }

    /// An item as the server saves it, without a slot.
    fn form_of(&mut self, item: &Item<Thing>) -> Result<Compound> {
        let mut form = match self.form(&item.stack)? {
            Form::Plain(name) => {
                let mut form = Compound::new();
                form.insert("id", Nbt::String(name.to_string()));
                form
            }
            Form::Whole(form) => Compound::from_bytes(&form)?,
        };
        let count = i32::try_from(item.count).unwrap_or(i32::MAX);
        form.insert("count", Nbt::Int(count));
        Ok(form)
    }

    fn most_health(&self) -> f64 {
        let all = self.data.get(ATTRIBUTES).and_then(Nbt::as_list);
        let mut all = all.unwrap_or_default().iter().filter_map(Nbt::as_compound);
        let own = all.find(|one| one.get("id").and_then(Nbt::as_str) == Some(MOST_HEALTH));
        let base = own.and_then(|own| own.get("base")?.as_f64());
        base.unwrap_or(20.0)
    }

    fn put_most_health(&mut self, most: f64) {
        let all = self.data.get(ATTRIBUTES).and_then(Nbt::as_list);
        let mut all = all.unwrap_or_default().to_vec();
        let own = all.iter_mut().find_map(|one| match one {
            Nbt::Compound(one) if one.get("id").and_then(Nbt::as_str) == Some(MOST_HEALTH) => {
                Some(one)
            }
            _ => None,
        });
        if let Some(own) = own {
            own.insert("base", Nbt::Double(most));
        } else {
            let mut own = Compound::new();
            own.insert("id", Nbt::String(MOST_HEALTH.into()));
            own.insert("base", Nbt::Double(most));
            all.push(Nbt::Compound(own));
        }
        self.set(ATTRIBUTES, Nbt::List(all));
    }

    fn effects(&self) -> Value<Thing> {
        let mut all = Vec::new();
        for one in self
            .data
            .get(EFFECTS)
            .and_then(Nbt::as_list)
            .unwrap_or_default()
        {
            let mut next = one.as_compound();
            // The id is only said once.
            let id = next.and_then(|one| one.get("id")?.as_str());
            while let (Some(one), Some(id)) = (next, id) {
                all.push(effect(id, one));
                next = one.get("hidden_effect").and_then(Nbt::as_compound);
            }
        }
        let more = self.data.get(EXTRA_HEALTH).and_then(Nbt::as_f64);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the game has no more of it"
        )]
        Value::Effects(all, more.unwrap_or(0.0) as f32)
    }

    fn put_effects(&mut self, all: &[Effect], more: f32) {
        let mut list: Vec<Nbt> = Vec::new();
        let mut hidden: Option<(&str, Compound)> = None;
        for effect in all.iter().rev() {
            let mut one = effect_form(effect);
            match hidden.take() {
                Some((id, below)) if id == &*effect.id => {
                    one.insert("hidden_effect", Nbt::Compound(below));
                }
                Some((_, other)) => list.push(Nbt::Compound(other)),
                None => {}
            }
            hidden = Some((&effect.id, one));
        }
        list.extend(hidden.map(|(_, one)| Nbt::Compound(one)));
        self.set(EFFECTS, Nbt::List(list));
        self.set(EXTRA_HEALTH, Nbt::Float(more));
    }

    fn put_point(&mut self, point: Option<&Point>) {
        let mut one = Compound::new();
        if let Some(point) = point {
            one.insert("dimension", Nbt::String(point.world.to_string()));
            one.insert("pos", Nbt::IntArray(point.at.to_vec()));
            one.insert("yaw", Nbt::Float(point.yaw));
            one.insert("pitch", Nbt::Float(point.pitch));
            one.insert("forced", Nbt::Byte(point.is_forced.into()));
        }
        // An empty one is none for the server.
        self.set("respawn", Nbt::Compound(one));
    }
}

fn slot_of(item: &Compound) -> Option<u8> {
    u8::try_from(item.get("Slot")?.as_i64()?).ok()
}

fn effect(id: &str, from: &Compound) -> Effect {
    let number = |name: &str| {
        let number = from.get(name).and_then(Nbt::as_i64);
        number.and_then(|number| i32::try_from(number).ok())
    };
    let has = |name: &str, usual| from.get(name).and_then(Nbt::as_bool).unwrap_or(usual);
    let shows = has("show_particles", true);
    let mut flags = 0;
    for (is_set, flag) in [
        (has("ambient", false), effect_flag::AMBIENT),
        (!shows, effect_flag::HIDE_PARTICLES),
        (!has("show_icon", shows), effect_flag::HIDE_ICON),
    ] {
        flags |= if is_set { flag } else { 0 };
    }
    Effect {
        id: id.into(),
        amplifier: number("amplifier").unwrap_or(0),
        duration: number("duration").unwrap_or(0),
        flags,
    }
}

fn effect_form(effect: &Effect) -> Compound {
    let is = |flag: u32| Nbt::Byte((effect.flags & flag != 0).into());
    let is_not = |flag: u32| Nbt::Byte((effect.flags & flag == 0).into());
    let level = u8::try_from(effect.amplifier).unwrap_or(u8::MAX);
    let mut one = Compound::new();
    one.insert("id", Nbt::String(effect.id.to_string()));
    one.insert("amplifier", Nbt::Byte(level.cast_signed()));
    one.insert("duration", Nbt::Int(effect.duration));
    one.insert("ambient", is(effect_flag::AMBIENT));
    one.insert("show_particles", is_not(effect_flag::HIDE_PARTICLES));
    one.insert("show_icon", is_not(effect_flag::HIDE_ICON));
    one
}

impl Stacks for Saved<'_> {
    type Stack = Thing;
    type Error = Error;

    fn version(&self) -> i32 {
        self.goods.version()
    }

    fn form(&mut self, stack: &Thing) -> Result<Form> {
        self.goods.form(stack, &mut self.closet)
    }

    fn stack(&mut self, version: i32, form: &Form) -> Option<Thing> {
        self.goods.stack(version, form, &mut self.closet)
    }

    fn most(&self, stack: &Thing) -> u32 {
        self.goods.most(stack)
    }

    fn is_same(&self, one: &Thing, other: &Thing) -> bool {
        one.is_same(other)
    }
}

impl Body for Saved<'_> {
    fn close(&mut self) -> Result<Vec<Item<Thing>>> {
        Ok(Vec::new())
    }

    fn read(&mut self, shares: Shares) -> Result<Worn<Thing>> {
        let mut worn = Vec::new();
        for share in shares.iter() {
            let value = match share {
                Share::InventoryContents => Value::Items(self.list("Inventory", 36)?),
                Share::ArmorContents => Value::Items(self.equipment(&ARMOUR)?),
                Share::OffHand => Value::Items(self.equipment(&[OFF_HAND])?),
                Share::EnderChest => Value::Items(self.list("EnderItems", 27)?),
                Share::MaxHitPoints => Value::Number(self.most_health()),
                Share::PotionEffects => self.effects(),
                Share::BedSpawn | Share::LastLocation => continue,
                _ => match self.number(share) {
                    Some(number) => Value::Number(number),
                    None => soulworlds_core::carried::default(share),
                },
            };
            worn.push((share, value));
        }
        Ok(worn)
    }

    fn write(&mut self, new: &Outfit<Thing>) -> Result<()> {
        let is_dead = self
            .number(Share::HitPoints)
            .is_some_and(|health| health <= 0.0);
        for (share, value) in &new.worn {
            match (share, value) {
                (Share::InventoryContents, Value::Items(items)) => {
                    self.put_list("Inventory", 36, items)?;
                }
                (Share::EnderChest, Value::Items(items)) => {
                    self.put_list("EnderItems", 27, items)?;
                }
                (Share::ArmorContents, Value::Items(items)) => {
                    self.put_equipment(&ARMOUR, items)?;
                }
                (Share::OffHand, Value::Items(items)) => {
                    self.put_equipment(&[OFF_HAND], items)?;
                }
                (Share::MaxHitPoints, Value::Number(most)) => self.put_most_health(*most),
                (_, Value::Effects(all, more)) => self.put_effects(all, *more),
                // Whoever has died while they left still has to come back.
                (Share::HitPoints, _) if is_dead => {}
                (share, Value::Number(number)) => {
                    let own = NUMBERS.iter().find(|(own, ..)| own == share);
                    if let Some((_, name, kind)) = own {
                        let number = if *name == HEALTH && *number <= 0.0 {
                            20.0
                        } else {
                            *number
                        };
                        self.set(name, kind.nbt(number));
                    }
                }
                _ => {}
            }
        }
        if let Some(point) = &new.point {
            self.put_point(point.as_ref());
        }
        Ok(())
    }

    fn note(&mut self, record: &Record) -> Result<()> {
        let values = data::with_record(&self.data, record);
        self.set(data::VALUES, Nbt::Compound(values));
        Ok(())
    }
}

impl As {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a number that is too large becomes the largest one"
    )]
    const fn nbt(self, number: f64) -> Nbt {
        match self {
            Self::Short => Nbt::Short(number as i16),
            Self::Whole => Nbt::Int(number as i32),
            Self::Float => Nbt::Float(number as f32),
            Self::Double => Nbt::Double(number),
        }
    }
}
