//! What a share is worth, and how that is stored: items in the game's own form, everything else as
//! numbers.

use std::sync::Arc;

use super::{Bytes, NotRead};
use crate::group::Share;

/// An item in one of the slots of a share, counted from 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Item<S> {
    /// The slot.
    pub slot: u8,
    /// How many.
    pub count: u32,
    /// Which one, without its number.
    pub stack: S,
}

/// How an item is stored.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// One of a kind without anything special, by its id such as `minecraft:stone`.
    Plain(Arc<str>),
    /// The game's own form (NBT). The number in it does not count.
    Whole(Arc<[u8]>),
}

/// The items of a server.
pub trait Stacks {
    /// One of them.
    type Stack: Clone;
    /// Why the server has refused something.
    type Error;

    /// The version of the game's own form.
    fn version(&self) -> i32;
    /// How an item is stored.
    fn form(&mut self, stack: &Self::Stack) -> Result<Form, Self::Error>;
    /// The way back, also from an earlier version; `None` if there is no such item now.
    fn stack(&mut self, version: i32, form: &Form) -> Option<Self::Stack>;
    /// How many fit into a slot.
    fn most(&self, stack: &Self::Stack) -> u32;
    /// Whether two of them can lie in one slot.
    fn is_same(&self, one: &Self::Stack, other: &Self::Stack) -> bool;
}

/// An effect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    /// Its id, such as `minecraft:speed`.
    pub id: Box<str>,
    /// Its level, counted from 0.
    pub amplifier: i32,
    /// In ticks; -1 for one without an end.
    pub duration: i32,
    /// How the server shows it, as bits.
    pub flags: u32,
}

/// What could be read, and the items nobody knows at the moment, as they are stored.
type Read<T> = Result<(T, Option<Vec<u8>>), NotRead>;

/// Slot, number and form.
type Packed = (u8, u32, Form);

/// What a share is worth.
#[derive(Clone, Debug, PartialEq)]
pub enum Value<S> {
    /// Items.
    Items(Vec<Item<S>>),
    /// A number.
    Number(f64),
    /// Effects, and the health they have added. One that is hidden by a stronger one comes behind it.
    Effects(Vec<Effect>, f32),
}

/// How many slots a share has; `None` if it is not made of items.
pub fn slots(share: Share) -> Option<u8> {
    match share {
        Share::InventoryContents => Some(36),
        Share::OffHand => Some(1),
        Share::ArmorContents => Some(4),
        Share::EnderChest => Some(27),
        _ => None,
    }
}

/// What somebody has who has nothing yet: that of the game.
pub fn default<S>(share: Share) -> Value<S> {
    if slots(share).is_some() {
        return Value::Items(Vec::new());
    }
    match share {
        Share::PotionEffects => Value::Effects(Vec::new(), 0.0),
        Share::HitPoints | Share::MaxHitPoints | Share::FoodLevel => Value::Number(20.0),
        Share::RemainingAir | Share::MaximumAir => Value::Number(300.0),
        Share::Saturation => Value::Number(5.0),
        _ => Value::Number(0.0),
    }
}

/// Whether it is the default, which takes no room.
pub(super) fn is_default<S>(share: Share, value: &Value<S>) -> bool {
    match (value, default::<S>(share)) {
        (Value::Items(items), _) => items.is_empty(),
        (Value::Number(own), Value::Number(usual)) => (own - usual).abs() < 1e-9,
        (Value::Effects(all, more), _) => all.is_empty() && *more <= 0.0,
        _ => false,
    }
}

/// As it is stored.
pub(super) fn pack<B: Stacks>(
    value: &Value<B::Stack>,
    stacks: &mut B,
) -> Result<Vec<u8>, B::Error> {
    let Value::Items(items) = value else {
        return Ok(pack_other(stacks.version(), value));
    };
    let forms = items.iter().map(|item| {
        let form = stacks.form(&item.stack)?;
        Ok((item.slot, item.count, form))
    });
    let forms = forms.collect::<Result<Vec<_>, _>>()?;
    Ok(pack_forms(stacks.version(), &forms))
}

/// The same for what is not made of items.
pub(super) fn pack_other<S>(version: i32, value: &Value<S>) -> Vec<u8> {
    let mut out = Vec::new();
    match value {
        Value::Items(_) => {}
        Value::Number(number) => out.extend(number.to_le_bytes()),
        Value::Effects(all, more) => {
            out.extend(version.to_le_bytes());
            out.extend(more.to_le_bytes());
            out.extend(count_of(all.len()));
            for effect in all {
                put_text(&mut out, &effect.id);
                out.extend(effect.amplifier.to_le_bytes());
                out.extend(effect.duration.to_le_bytes());
                out.extend(effect.flags.to_le_bytes());
            }
        }
    }
    out
}

/// What somebody has who has nothing yet, as it is stored.
pub(super) fn pack_default(share: Share) -> Vec<u8> {
    match default::<()>(share) {
        // No item needs no version.
        Value::Items(_) => pack_forms(0, &[]),
        // The respawn points stand one behind another.
        _ if share == Share::BedSpawn => Vec::new(),
        other => pack_other(0, &other),
    }
}

/// The way back, and those items the server does not know at the moment, as they are stored.
pub(super) fn unpack<B: Stacks>(
    share: Share,
    bytes: &[u8],
    stacks: &mut B,
) -> Read<Value<B::Stack>> {
    if let Some(slots) = slots(share) {
        let (items, rest) = unpack_items(bytes, slots, stacks)?;
        return Ok((Value::Items(items), rest));
    }
    let mut from = Bytes(bytes);
    if share != Share::PotionEffects {
        return Ok((Value::Number(from.double()?), None));
    }
    let _version: [u8; 4] = from.array()?;
    let more = from.float()?;
    let mut all = Vec::new();
    for _ in 0..u16::from_le_bytes(from.array()?) {
        all.push(Effect {
            id: text(&mut from)?.into(),
            amplifier: from.whole()?,
            duration: from.whole()?,
            flags: u32::from_le_bytes(from.array()?),
        });
    }
    Ok((Value::Effects(all, more), None))
}

/// The items in it below this slot, and those that nobody knows as they are stored.
pub(super) fn unpack_items<B: Stacks>(
    bytes: &[u8],
    slots: u8,
    stacks: &mut B,
) -> Read<Vec<Item<B::Stack>>> {
    let (version, forms) = read_forms(bytes)?;
    let (mut items, mut rest) = (Vec::with_capacity(forms.len()), Vec::new());
    // Many slots often have the same.
    let mut last: Option<(Form, Option<B::Stack>)> = None;
    for (slot, count, form) in forms {
        if slot >= slots {
            return Err(NotRead);
        }
        let stack = match &last {
            Some((own, stack)) if *own == form => stack.clone(),
            _ => stacks.stack(version, &form),
        };
        match &stack {
            Some(stack) => items.push(Item {
                slot,
                count,
                stack: stack.clone(),
            }),
            None => rest.push((slot, count, form.clone())),
        }
        last = Some((form, stack));
    }
    let rest = (!rest.is_empty()).then(|| pack_forms(version, &rest));
    Ok((items, rest))
}

/// The version, each form once, then slot, number and form of each item.
pub(super) fn pack_forms(version: i32, items: &[Packed]) -> Vec<u8> {
    let mut kinds: Vec<&Form> = Vec::new();
    let of = items.iter().map(|(.., form)| {
        let known = kinds.iter().position(|kind| *kind == form);
        known.unwrap_or_else(|| {
            kinds.push(form);
            kinds.len() - 1
        })
    });
    let of: Vec<_> = of.collect();
    let mut out = version.to_le_bytes().to_vec();
    out.extend(count_of(kinds.len()));
    for kind in kinds {
        let (is_whole, bytes) = match kind {
            Form::Plain(id) => (0, id.as_bytes()),
            Form::Whole(bytes) => (1, &**bytes),
        };
        out.push(is_whole);
        out.extend(u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_le_bytes());
        out.extend(bytes);
    }
    out.extend(count_of(items.len()));
    for ((slot, count, _), kind) in items.iter().zip(of) {
        out.push(*slot);
        out.extend(count.to_le_bytes());
        out.extend(count_of(kind));
    }
    out
}

fn read_forms(bytes: &[u8]) -> Result<(i32, Vec<Packed>), NotRead> {
    let mut from = Bytes(bytes);
    let version = from.whole()?;
    let mut kinds = Vec::new();
    for _ in 0..u16::from_le_bytes(from.array()?) {
        let [is_whole] = from.array()?;
        let length = u32::from_le_bytes(from.array()?);
        let bytes = from.take(length.try_into().map_err(|_| NotRead)?)?;
        kinds.push(match is_whole {
            0 => Form::Plain(std::str::from_utf8(bytes).map_err(|_| NotRead)?.into()),
            1 => Form::Whole(bytes.into()),
            _ => return Err(NotRead),
        });
    }
    let mut items = Vec::new();
    for _ in 0..u16::from_le_bytes(from.array()?) {
        let [slot] = from.array()?;
        let count = u32::from_le_bytes(from.array()?);
        let kind = usize::from(u16::from_le_bytes(from.array()?));
        items.push((slot, count, kinds.get(kind).ok_or(NotRead)?.clone()));
    }
    // Bytes behind it would be lost.
    if !from.0.is_empty() {
        return Err(NotRead);
    }
    Ok((version, items))
}

/// An item that is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    /// The version of its form.
    pub version: i32,
    /// How many.
    pub count: u32,
    /// Which one.
    pub form: Form,
}

/// The items in it; none if it cannot be read.
pub(super) fn stored(bytes: &[u8]) -> Vec<Stored> {
    let (version, items) = read_forms(bytes).unwrap_or_default();
    let stored = items.into_iter().map(|(_, count, form)| Stored {
        version,
        count,
        form,
    });
    stored.collect()
}

/// What of the items in `now` is not in `then`, each as items are stored. What cannot be read counts as
/// new, so that nothing is lost.
pub(super) fn more(now: &[&[u8]], then: &[&[u8]]) -> Vec<Vec<u8>> {
    let mut known: Vec<_> = then.iter().flat_map(|bytes| stored(bytes)).collect();
    let mut all = Vec::new();
    for bytes in now {
        let Ok((version, mut items)) = read_forms(bytes) else {
            all.push(bytes.to_vec());
            continue;
        };
        for (_, count, form) in &mut items {
            let same = known
                .iter_mut()
                .filter(|own| own.version == version && own.form == *form);
            for own in same {
                let both = own.count.min(*count);
                own.count -= both;
                *count -= both;
            }
        }
        items.retain(|(_, count, _)| *count > 0);
        if !items.is_empty() {
            all.push(pack_forms(version, &items));
        }
    }
    all
}

/// No inventory has nearly as many.
fn count_of(count: usize) -> [u8; 2] {
    u16::try_from(count).unwrap_or(u16::MAX).to_le_bytes()
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend(count_of(text.len()));
    out.extend(text.as_bytes());
}

fn text<'a>(from: &mut Bytes<'a>) -> Result<&'a str, NotRead> {
    let length = u16::from_le_bytes(from.array()?);
    std::str::from_utf8(from.take(length.into())?).map_err(|_| NotRead)
}

/// Puts more items beside those that are there, first onto what is the same. Answers what does not
/// fit.
pub(super) fn fit<B: Stacks>(
    there: &mut Vec<Item<B::Stack>>,
    slots: u8,
    more: Vec<Item<B::Stack>>,
    stacks: &B,
) -> Vec<Item<B::Stack>> {
    let mut left = Vec::new();
    for mut item in more {
        let most = stacks.most(&item.stack).max(1);
        for own in there.iter_mut() {
            if item.count > 0 && own.count < most && stacks.is_same(&own.stack, &item.stack) {
                let moved = item.count.min(most - own.count);
                own.count += moved;
                item.count -= moved;
            }
        }
        let is_free = |there: &[Item<_>], slot: &u8| there.iter().all(|own| own.slot != *slot);
        while item.count > 0
            && let Some(slot) = (0..slots).find(|slot| is_free(there, slot))
        {
            // One that was larger than a slot allows stays whole, as it was.
            let count = item.count;
            item.count = 0;
            let stack = item.stack.clone();
            there.push(Item { slot, count, stack });
        }
        if item.count > 0 {
            left.push(item);
        }
    }
    left
}
