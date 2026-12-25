//! The respawn point. The server has one for each player, in a world it knows by name.

use super::{Bytes, NotRead, Now, Record, Then};
use crate::name::Key;

/// A respawn point as the server has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// The name of its world.
    pub world: Key,
    /// The block of the bed or anchor, or what a command has named.
    pub at: [i32; 3],
    /// The direction one looks, in degrees.
    pub yaw: f32,
    /// How far down one looks, in degrees.
    pub pitch: f32,
    /// Whether one comes back there without a bed or anchor.
    pub is_forced: bool,
}

/// A respawn point, and which world it is in.
#[derive(Clone, Debug, PartialEq)]
pub struct Bed {
    /// The world.
    pub world: Then,
    /// The block.
    pub at: [i32; 3],
    /// The direction one looks, in degrees.
    pub yaw: f32,
    /// How far down one looks, in degrees.
    pub pitch: f32,
    /// Whether one comes back there without a bed or anchor.
    pub is_forced: bool,
}

/// What has to become of the respawn point the server has.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// It stays.
    Keep,
    /// It means a world that is not there.
    Clear,
    /// This one takes its place.
    Set(Point),
}

impl Bed {
    /// A point in a world.
    pub fn new(point: &Point, world: Then) -> Self {
        Self {
            world,
            at: point.at,
            yaw: point.yaw,
            pitch: point.pitch,
            is_forced: point.is_forced,
        }
    }

    /// As the server has it, in the world with this name.
    pub(super) fn point(&self, world: Key) -> Point {
        Point {
            world,
            at: self.at,
            yaw: self.yaw,
            pitch: self.pitch,
            is_forced: self.is_forced,
        }
    }

    pub(super) fn read(from: &mut Bytes<'_>) -> Result<Self, NotRead> {
        Ok(Self {
            world: Then::read(from)?,
            at: [from.whole()?, from.whole()?, from.whole()?],
            yaw: from.float()?,
            pitch: from.float()?,
            is_forced: from.array()? != [0],
        })
    }

    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.world.to_bytes();
        out.extend(self.at.iter().flat_map(|axis| axis.to_le_bytes()));
        out.extend(self.yaw.to_le_bytes());
        out.extend(self.pitch.to_le_bytes());
        out.push(self.is_forced.into());
        out
    }
}

/// Which world a point is in: the one written down with it, or the one of this name now if it was
/// set since without anybody hearing of it.
fn world_of(record: &Record, point: &Point, now: &Now<'_>) -> Then {
    let noted = record.bed().map(|bed| (bed.at, bed.world));
    match noted {
        Some((at, world)) if at == point.at && world.key == point.world => world,
        _ => now.then(point.world.clone()),
    }
}

/// Makes the record and the server's respawn point fit the worlds of now. A point in a world whose
/// name another one has is set aside, and comes back with its world unless there is a newer one.
pub fn settle(record: &mut Record, point: Option<&Point>, now: &Now<'_>) -> Change {
    let mut change = Change::Keep;
    let mut bed = point.map(|point| Bed::new(point, world_of(record, point, now)));
    if let Some(own) = bed.as_mut().filter(|bed| bed.world.identity.is_some()) {
        let has_name = now.identity(&own.world.key);
        match now.name_of(&own.world) {
            Some(key) if key != own.world.key => {
                change = Change::Set(own.point(key.clone()));
                own.world.key = key;
            }
            Some(_) => {}
            // Nobody has the name either: the server leaves such a point alone.
            None if has_name.is_none() => {}
            None => {
                record.keep_bed(own);
                bed = None;
                change = Change::Clear;
            }
        }
    }
    if bed.is_none() {
        let mut kept = record.kept_beds().rev();
        let back = kept.find_map(|bed| Some((now.name_of(&bed.world)?, bed)));
        drop(kept);
        if let Some((key, mut back)) = back {
            back.world.key = key.clone();
            change = Change::Set(back.point(key));
            bed = Some(back);
        }
    }
    if bed.is_some() {
        record.retain_beds(|bed| now.name_of(&bed.world).is_none());
    }
    record.set_bed(bed.as_ref());
    change
}

#[cfg(test)]
mod tests {
    use super::super::tests::then;
    use super::*;
    use crate::view::View;
    use crate::world::{Entry, Environment, Identity};

    fn worlds(all: &[(&str, u128)]) -> View {
        let entries = all.iter().map(|&(name, identity)| {
            let mut entry = Entry::new(name, Key::parse(name).unwrap(), Environment::Normal);
            entry.identity = Some(Identity(identity));
            entry
        });
        View::new(std::sync::Arc::default(), entries.collect())
    }

    fn point(world: &str, x: i32) -> Point {
        Point {
            world: Key::parse(world).unwrap(),
            at: [x, 64, 0],
            yaw: 90.0,
            pitch: 0.0,
            is_forced: false,
        }
    }

    /// What the server has afterwards.
    fn settled(record: &mut Record, has: Option<Point>, all: &[(&str, u128)]) -> Option<Point> {
        let view = worlds(all);
        let now = Now {
            view: &view,
            others: &|_| None,
        };
        let change = settle(record, has.as_ref(), &now);
        *record = Record::read(&record.to_bytes()).unwrap();
        match change {
            Change::Keep => has,
            Change::Clear => None,
            Change::Set(point) => Some(point),
        }
    }

    #[test]
    fn a_bed_waits_for_its_world() {
        let mut record = Record::default();
        let own = Some(point("arena", 1));
        let has = settled(&mut record, own.clone(), &[("arena", 7), ("b", 1)]);
        assert_eq!(has, own);
        // Deleted: nobody comes back there, and nothing has to be done.
        let has = settled(&mut record, has, &[("b", 1)]);
        assert_eq!(has, own);
        // Made anew: a bed at the same place is not theirs.
        let has = settled(&mut record, has, &[("arena", 8), ("b", 1)]);
        assert_eq!((has, record.kept_beds().count()), (None, 1));
        // Brought back in its place, and once more with the other one.
        let has = settled(&mut record, None, &[("arena", 7)]);
        assert_eq!((&has, record.kept_beds().count()), (&own, 0));
        let has = settled(&mut record, has, &[("arena", 8), ("old", 7)]);
        assert_eq!(has, Some(point("old", 1)));
    }

    #[test]
    fn a_newer_bed_wins() {
        let mut record = Record::default();
        let has = settled(&mut record, Some(point("arena", 1)), &[("arena", 7)]);
        let has = settled(&mut record, has, &[("arena", 8), ("b", 1)]);
        assert_eq!(has, None);
        let newer = Some(point("b", 5));
        let both = &[("arena", 8), ("b", 1)];
        assert_eq!(settled(&mut record, newer.clone(), both), newer);
        assert_eq!(record.kept_beds().count(), 1);
        assert_eq!(
            settled(&mut record, newer.clone(), &[("arena", 7), ("b", 1)]),
            newer
        );
        assert_eq!(record.kept_beds().count(), 0);
    }

    #[test]
    fn worlds_that_change_places_give_each_their_bed() {
        let mut record = Record::default();
        let has = settled(&mut record, Some(point("arena", 1)), &[("arena", 7)]);
        settled(&mut record, has, &[("arena", 8)]);
        // A bed in the new one, then the old one takes its place.
        let has = settled(&mut record, Some(point("arena", 2)), &[("arena", 8)]);
        let has = settled(&mut record, has, &[("arena", 7)]);
        assert_eq!(has, Some(point("arena", 1)));
        let has = settled(&mut record, has, &[("arena", 8)]);
        assert_eq!(has, Some(point("arena", 2)));
    }

    #[test]
    fn a_point_that_nobody_has_told_of_belongs_to_the_world_of_now() {
        let mut record = Record::default();
        record.set_bed(Some(&Bed::new(&point("arena", 1), then("arena", 7))));
        // The same world, another block: another plugin has set it.
        let other = Some(point("arena", 9));
        assert_eq!(settled(&mut record, other.clone(), &[("arena", 8)]), other);
        assert_eq!(record.bed().unwrap().world, then("arena", 8));
        // A world nobody knows is left alone.
        let odd = Some(point("sky:odd", 1));
        assert_eq!(settled(&mut record, odd.clone(), &[]), odd);
    }
}
