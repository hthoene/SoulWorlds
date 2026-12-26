//! What a player's own record says: which world they are in and which one their respawn point is in,
//! what they have left in worlds that are not there now, and the inventories they do not carry.
//!
//! The server keeps a world by its name, which another world can have by the time somebody comes
//! back. The record has its identity as well, and only where both fit is the server's place meant.
//! It is saved with the player, in one go with everything else they have.

mod bed;
mod bring;
pub mod changes;
mod dress;
mod join;
mod order;
mod set;
mod value;

use std::fmt;
use std::sync::Arc;

pub use bed::{Bed, Change, Point, settle};
pub use bring::{Bringing, Brought, Came, Counted, Found, Goods, Had, Import};
pub use dress::{Body, Going, Outfit, Seat, Unread, Worn, dress};
pub use join::{Destination, Stand, first_place, stand};
pub use order::{Order, Owed, Spot, Told, run, unwrap, wrap};
pub use set::Set;
pub use value::{Effect, Form, Item, Stacks, Stored, Value, default, slots};

use crate::destination::Place;
use crate::group::{Owner, Share, Wants};
use crate::name::Key;
use crate::view::View;
use crate::world::Identity;

/// The first byte. Another one: a later SoulWorlds has changed what is in it for good. New fields do
/// not need that.
const VERSION: u8 = 1;

/// So many worlds are remembered with a bed, and as many with a place. Those of worlds that are
/// gone for good have to go at some time, and nobody can say of a world that it never comes back.
const AT_MOST: usize = 64;

/// What a field is. A new one is a number here; earlier versions keep it as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Field(u8);

impl Field {
    /// The world the player is in.
    const AT: Self = Self(1);
    /// The respawn point and its world.
    const BED: Self = Self(2);
    /// A respawn point that was set aside, once for each.
    const KEPT_BED: Self = Self(3);
    /// Where the player was last in a world they are not in, once for each.
    const PLACE: Self = Self(4);
    /// Whose sets the player carries.
    const WEARS: Self = Self(5);
    /// A set the player does not carry, once for each.
    const SET: Self = Self(6);
    /// Where the player was last in a world or group that remembers it, once for each.
    const LAST: Self = Self(7);
    /// An import that has been here, once for each source.
    const IMPORT: Self = Self(10);
    /// The number of the last change for many players that is done.
    const DONE: Self = Self(8);
    /// What such a change has replaced, once for each.
    const BEFORE: Self = Self(9);
    /// Items on their way to somebody else, once for each.
    const OWED: Self = Self(11);
    /// The numbers of the items that have come from somebody else.
    const GOT: Self = Self(12);
}

/// A field with its bytes.
type Entry = (Field, Arc<[u8]>);

/// The record. It is kept as the bytes it is saved as, so what this version does not know survives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    fields: Vec<Entry>,
}

/// It is damaged, or of a version that does not exist yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotRead;

/// A world as it was when something was written down about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Then {
    /// Which world it was; `None` if nobody knew.
    pub identity: Option<Identity>,
    /// Its name for the server.
    pub key: Key,
}

/// Where somebody was in a world.
#[derive(Clone, Debug, PartialEq)]
pub struct LastPlace {
    /// The world.
    pub world: Then,
    /// The coordinates.
    pub at: [f64; 3],
    /// The direction one looks, in degrees.
    pub yaw: f32,
    /// How far down one looks, in degrees.
    pub pitch: f32,
}

impl Record {
    /// Reads one.
    pub fn read(bytes: &[u8]) -> Result<Self, NotRead> {
        let mut rest = Bytes(bytes);
        if rest.array()? != [VERSION] {
            return Err(NotRead);
        }
        let mut fields = Vec::new();
        while !rest.0.is_empty() {
            let [field] = rest.array()?;
            let length = u32::from_le_bytes(rest.array()?);
            let length = usize::try_from(length).map_err(|_| NotRead)?;
            fields.push((Field(field), rest.take(length)?.into()));
        }
        Ok(Self { fields })
    }

    /// As it is saved.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        for (Field(field), bytes) in &self.fields {
            // Nothing in it comes near that length.
            let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
            out.push(*field);
            out.extend(length.to_le_bytes());
            out.extend(&**bytes);
        }
        out
    }

    /// The world the player is in.
    pub fn at(&self) -> Option<Then> {
        self.first(Field::AT, Then::read)
    }

    /// Notes the world the player is in.
    pub fn set_at(&mut self, world: &Then) {
        self.set(Field::AT, Some(world.to_bytes()));
    }

    /// The respawn point as it was seen last, and which world it is in.
    pub fn bed(&self) -> Option<Bed> {
        self.first(Field::BED, Bed::read)
    }

    /// Notes the respawn point.
    pub fn set_bed(&mut self, bed: Option<&Bed>) {
        self.set(Field::BED, bed.map(Bed::to_bytes));
    }

    /// The respawn points in worlds that are not there now, the newest last.
    pub fn kept_beds(&self) -> impl DoubleEndedIterator<Item = Bed> {
        self.all(Field::KEPT_BED, Bed::read)
    }

    /// Keeps a respawn point for when its world is back.
    pub(crate) fn keep_bed(&mut self, bed: &Bed) {
        let world = bed.world.clone();
        self.retain(Field::KEPT_BED, Bed::read, |other| {
            !other.world.is_same(&world)
        });
        self.add(Field::KEPT_BED, AT_MOST, bed.to_bytes());
    }

    /// Lets go of those respawn points that do not fit.
    pub(crate) fn retain_beds(&mut self, keep: impl Fn(&Bed) -> bool) {
        self.retain(Field::KEPT_BED, Bed::read, keep);
    }

    /// Where the player was last in the worlds they are not in, the newest last.
    pub fn places(&self) -> impl DoubleEndedIterator<Item = LastPlace> {
        self.all(Field::PLACE, LastPlace::read)
    }

    /// Notes where the player was last in a world.
    pub fn keep_place(&mut self, place: &LastPlace) {
        self.retain(Field::PLACE, LastPlace::read, |other| {
            !other.world.is_same(&place.world)
        });
        self.add(Field::PLACE, AT_MOST, place.to_bytes());
    }

    fn first<T>(&self, field: Field, read: fn(&mut Bytes<'_>) -> Result<T, NotRead>) -> Option<T> {
        self.all(field, read).next()
    }

    fn all<T>(
        &self,
        field: Field,
        read: fn(&mut Bytes<'_>) -> Result<T, NotRead>,
    ) -> impl DoubleEndedIterator<Item = T> {
        let own = self.fields.iter().filter(move |(own, _)| *own == field);
        own.filter_map(move |(_, bytes)| read(&mut Bytes(bytes)).ok())
    }

    fn set(&mut self, field: Field, bytes: Option<Vec<u8>>) {
        let at = self.fields.iter().position(|(own, _)| *own == field);
        match (at, bytes) {
            (Some(at), Some(bytes)) => self.fields[at].1 = bytes.into(),
            (Some(_), None) => self.fields.retain(|(own, _)| *own != field),
            (None, Some(bytes)) => self.fields.push((field, bytes.into())),
            (None, None) => {}
        }
    }

    /// Adds one of several. The oldest goes if there are too many.
    fn add(&mut self, field: Field, most: usize, bytes: Vec<u8>) {
        let is_it = |(own, _): &(Field, _)| *own == field;
        if self.fields.iter().filter(|one| is_it(one)).count() >= most
            && let Some(oldest) = self.fields.iter().position(is_it)
        {
            self.fields.remove(oldest);
        }
        self.fields.push((field, bytes.into()));
    }

    /// What cannot be read stays.
    fn retain<T>(
        &mut self,
        field: Field,
        read: fn(&mut Bytes<'_>) -> Result<T, NotRead>,
        keep: impl Fn(&T) -> bool,
    ) {
        self.fields.retain(|(own, bytes)| {
            *own != field || read(&mut Bytes(bytes)).as_ref().map_or(true, &keep)
        });
    }
}

impl Then {
    /// Whether both are the same world. Without an identity the name has to do.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self.identity, other.identity) {
            (Some(own), Some(other)) => own == other,
            _ => self.key == other.key,
        }
    }

    fn read(from: &mut Bytes<'_>) -> Result<Self, NotRead> {
        let identity = u128::from_le_bytes(from.array()?);
        let length = u16::from_le_bytes(from.array()?);
        let key = std::str::from_utf8(from.take(length.into())?).map_err(|_| NotRead)?;
        Ok(Self {
            identity: (identity != 0).then_some(Identity(identity)),
            key: Key::parse(key).ok_or(NotRead)?,
        })
    }

    fn to_bytes(&self) -> Vec<u8> {
        let key = self.key.as_str();
        // No key the server takes is longer.
        let length = u16::try_from(key.len()).unwrap_or(u16::MAX);
        let mut out = Vec::with_capacity(18 + key.len());
        out.extend(
            self.identity
                .map_or(0, |Identity(number)| number)
                .to_le_bytes(),
        );
        out.extend(length.to_le_bytes());
        out.extend(key.as_bytes());
        out
    }
}

impl LastPlace {
    fn read(from: &mut Bytes<'_>) -> Result<Self, NotRead> {
        Ok(Self {
            world: Then::read(from)?,
            at: [from.double()?, from.double()?, from.double()?],
            yaw: from.float()?,
            pitch: from.float()?,
        })
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.world.to_bytes();
        out.extend(self.at.iter().flat_map(|axis| axis.to_le_bytes()));
        out.extend(self.yaw.to_le_bytes());
        out.extend(self.pitch.to_le_bytes());
        out
    }
}

/// What is left to read.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], NotRead> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(NotRead)?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], NotRead> {
        self.take(N)?.try_into().map_err(|_| NotRead)
    }

    /// A number that is one.
    fn double(&mut self) -> Result<f64, NotRead> {
        let number = f64::from_le_bytes(self.array()?);
        number.is_finite().then_some(number).ok_or(NotRead)
    }

    fn float(&mut self) -> Result<f32, NotRead> {
        let number = f32::from_le_bytes(self.array()?);
        number.is_finite().then_some(number).ok_or(NotRead)
    }

    fn whole(&mut self) -> Result<i32, NotRead> {
        self.array().map(i32::from_le_bytes)
    }
}

/// The worlds of now, for what was written down earlier.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    /// The worlds.
    pub view: &'a View,
    /// The identity of a loaded world SoulWorlds does not know.
    pub others: &'a dyn Fn(&Key) -> Option<Identity>,
}

impl fmt::Debug for Now<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Now").finish_non_exhaustive()
    }
}

impl Now<'_> {
    /// Which world has this name; `None` if there is none or nobody knows.
    pub fn identity(&self, key: &Key) -> Option<Identity> {
        let known = self.view.get(key);
        known.map_or_else(|| (self.others)(key), |world| world.entry.identity)
    }

    /// The world with this name, as it is written down.
    pub fn then(&self, key: Key) -> Then {
        Then {
            identity: self.identity(&key),
            key,
        }
    }

    /// Whose sets belong into the world with this name.
    pub fn wants(&self, key: &Key) -> Wants {
        let Some(world) = self.view.get(key) else {
            return self.view.wants_of(key.short(), key, (self.others)(key));
        };
        let entry = &world.entry;
        let known = world
            .status
            .number()
            .and_then(|world| self.view.wants(world));
        known
            .cloned()
            .unwrap_or_else(|| self.view.wants_of(&entry.name, &entry.key, entry.identity))
    }

    /// The same for a world of earlier, which need not be there any more.
    pub fn wants_then(&self, world: &Then) -> Wants {
        let identity = world.identity;
        self.name_of(world).map_or_else(
            || self.view.wants_of(world.key.short(), &world.key, identity),
            |key| self.wants(&key),
        )
    }

    /// Where somebody goes who sets out for a world: the last location there, if there is one and they
    /// come from elsewhere. `places` are those of the player.
    pub fn last_location(
        &self,
        places: &[(Owner, LastPlace)],
        from: Option<&Key>,
        to: &Key,
    ) -> Option<Place> {
        let own = self.wants(to).owner(Share::LastLocation)?;
        let is_there = from.is_some_and(|from| {
            from == to || self.wants(from).owner(Share::LastLocation) == Some(own)
        });
        let (_, last) = places.iter().find(|(owner, _)| *owner == own)?;
        let world = self.name_of(&last.world).filter(|_| !is_there)?;
        Some(Place {
            world,
            at: last.at,
            pitch: last.pitch,
            yaw: last.yaw,
        })
    }

    /// What a world is called now: as it was if it still is, else what it was brought back as.
    /// `None` if it is not there.
    pub fn name_of(&self, world: &Then) -> Option<Key> {
        let own = world.identity?;
        if self.identity(&world.key) == Some(own) {
            return Some(world.key.clone());
        }
        let mut same = self
            .view
            .worlds()
            .iter()
            .filter(|world| world.entry.identity == Some(own));
        same.next().map(|world| world.entry.key.clone())
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Rng;

    use super::*;

    pub fn then(name: &str, identity: u128) -> Then {
        Then {
            identity: (identity != 0).then_some(Identity(identity)),
            key: Key::parse(name).unwrap(),
        }
    }

    fn place(name: &str, identity: u128, x: f64) -> LastPlace {
        LastPlace {
            world: then(name, identity),
            at: [x, 64.0, -3.5],
            yaw: 90.0,
            pitch: -10.0,
        }
    }

    #[test]
    fn what_a_later_version_has_added_survives() {
        let mut record = Record::default();
        record.set_at(&then("arena", 7));
        record.keep_place(&place("old", 8, 1.0));
        let mut bytes = record.to_bytes();
        // A field of its own, and something behind what is known of a place.
        bytes.extend([200, 3, 0, 0, 0, 1, 2, 3]);
        let mut longer = place("longer", 9, 2.0).to_bytes();
        longer.extend([4, 5]);
        let field = u32::try_from(longer.len()).unwrap().to_le_bytes();
        bytes.push(Field::PLACE.0);
        bytes.extend(field);
        bytes.extend(&longer);

        let mut record = Record::read(&bytes).unwrap();
        assert_eq!(record.to_bytes(), bytes);
        assert_eq!(record.places().count(), 2);
        record.set_at(&then("b", 1));
        record.keep_place(&place("old", 8, 3.0));
        let after = Record::read(&record.to_bytes()).unwrap();
        assert_eq!(after, record);
        let has = |part: &[u8]| after.to_bytes().windows(part.len()).any(|own| own == part);
        assert!(has(&[200, 3, 0, 0, 0, 1, 2, 3]) && has(&longer));
        assert_eq!(after.at(), Some(then("b", 1)));
        let all: Vec<_> = after.places().collect();
        assert_eq!(all, [place("longer", 9, 2.0), place("old", 8, 3.0)]);
    }

    #[test]
    fn damaged_records_do_no_harm() {
        let mut record = Record::default();
        record.set_at(&then("arena", 7));
        record.keep_place(&place("old", 8, 1.0));
        let whole = record.to_bytes();
        assert_eq!(Record::read(&[]), Err(NotRead));
        assert_eq!(Record::read(&[2]), Err(NotRead), "of a later version");
        assert_eq!(Record::read(&whole[..whole.len() - 1]), Err(NotRead));
        let mut random = Rng::new(5);
        for _ in 0..2000 {
            let mut bytes = whole.clone();
            for _ in 0..3 {
                let at = random.below(u32::try_from(bytes.len()).unwrap()) as usize;
                bytes[at] = random.next_u64().to_le_bytes()[0];
            }
            if let Ok(record) = Record::read(&bytes) {
                assert_eq!(record.to_bytes(), bytes);
                let _ = (record.at(), record.bed(), record.places().count());
            }
        }
    }

    #[test]
    fn a_world_has_one_place_and_the_oldest_goes_at_some_time() {
        let mut record = Record::default();
        for number in 0..70 {
            record.keep_place(&place(&format!("w{number}"), number + 1, 0.0));
        }
        record.keep_place(&place("another-name", 70, 5.0));
        let all: Vec<_> = record.places().collect();
        assert_eq!((all.len(), &all[0]), (AT_MOST, &place("w6", 7, 0.0)));
        assert_eq!(all.last(), Some(&place("another-name", 70, 5.0)));
    }
}
