//! Sets from elsewhere: they are made ready beside the game and put into a record in one step.
//!
//! What a player carries is newer than any file, so sets that are in use are never touched. A mark in
//! the record says which import has been here, so that repeating one brings nothing twice.

use super::set::Sets;
use super::value::{self, Effect, Form, Stored, Value, is_default};
use super::{Bed, Bytes, Field, LastPlace, NotRead, Now, Record};
use crate::group::{Share, Shares, Whose};

/// So many imports are remembered with a player: one for each source.
const MOST_MARKS: usize = 64;
/// The player has been in the game since.
const PLAYED: u8 = 1;
/// The record was empty before.
const FRESH: u8 = 2;

/// What stands in a file about a share.
#[derive(Clone, Debug, PartialEq)]
pub enum Had {
    /// Items by slot.
    Items(Vec<(u8, Stored)>),
    /// A number.
    Number(f64),
    /// Effects.
    Effects(Vec<Effect>),
    /// The respawn point.
    Bed(Bed),
}

/// A set out of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// What it says, each share at most once.
    pub shares: Vec<(Share, Had)>,
    /// Where the player was last.
    pub last: Option<LastPlace>,
}

/// Knows the items of this server.
pub trait Goods {
    /// The version of the game's own form.
    fn version(&self) -> i32;
    /// How an item is stored in this version; `None` if there is no such item now.
    fn renew(&mut self, item: &Stored) -> Option<Form>;
}

/// Sets that are ready to go into a record.
#[derive(Clone, Debug, Default)]
pub struct Brought {
    /// Those that are in use, by what the files say.
    live: Vec<(Whose, Shares)>,
    sets: Vec<Ready>,
}

#[derive(Clone, Debug)]
struct Ready {
    whose: Whose,
    shares: Vec<Part>,
    last: Option<LastPlace>,
}

#[derive(Clone, Debug)]
struct Part {
    share: Share,
    /// `None` if it is that of the beginning.
    bytes: Option<Vec<u8>>,
    /// Items the server does not know, or without a slot.
    left: Vec<Vec<u8>>,
    items: u64,
}

/// Which import it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Import {
    /// Which one of the same source.
    pub number: u64,
    /// Where it comes from; each source is remembered for itself.
    pub source: u128,
    /// Whether sets that are there give way.
    pub replaces: bool,
}

/// What has become of a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// The sets are in the record now.
    Yes,
    /// This import has been here already.
    Already,
    /// The player has played since an earlier import from there.
    Played,
    /// There was nothing.
    Nothing,
}

/// It, and what became of each set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bringing {
    /// Whether.
    pub came: Came,
    /// Whether SoulWorlds has kept nothing with the player before.
    pub is_fresh: bool,
    /// The sets with their items in the files and in the record.
    pub sets: Vec<Counted>,
}

/// The items of a set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted {
    /// Whose it is.
    pub whose: Whose,
    /// Those in the files.
    pub before: u64,
    /// Those that were put into the record.
    pub after: u64,
    /// Whether the player carries the set, at least in part.
    pub is_live: bool,
}

struct Mark {
    source: u128,
    number: u64,
    flags: u8,
}

impl Mark {
    fn read(from: &mut Bytes<'_>) -> Result<Self, NotRead> {
        let source = u128::from_le_bytes(from.array()?);
        let number = u64::from_le_bytes(from.array()?);
        let [flags] = from.array()?;
        Ok(Self {
            source,
            number,
            flags,
        })
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.source.to_le_bytes().to_vec();
        out.extend(self.number.to_le_bytes());
        out.push(self.flags);
        out
    }

    const fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

impl Brought {
    /// None yet. `live` are the sets the player carries as far as the files know.
    pub const fn new(live: Vec<(Whose, Shares)>) -> Self {
        Self {
            live,
            sets: Vec::new(),
        }
    }

    /// Whether there is none.
    pub const fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }

    /// Makes a set ready. An item the server does not know is kept as it is and told to `unknown` with
    /// its slot; the player gets it once the server knows it.
    pub fn add(
        &mut self,
        whose: Whose,
        found: Found,
        goods: &mut dyn Goods,
        unknown: &mut dyn FnMut(Share, u8),
    ) {
        let shares = found.shares.into_iter().map(|(share, had)| {
            let mut unknown = |slot| unknown(share, slot);
            ready(share, had, goods, &mut unknown)
        });
        let shares: Vec<_> = shares.collect();
        if !shares.is_empty() || found.last.is_some() {
            self.sets.push(Ready {
                whose,
                shares,
                last: found.last,
            });
        }
    }
}

fn ready(share: Share, had: Had, goods: &mut dyn Goods, unknown: &mut dyn FnMut(u8)) -> Part {
    let mut part = Part {
        share,
        bytes: None,
        left: Vec::new(),
        items: 0,
    };
    let version = goods.version();
    let other = match had {
        Had::Items(items) => {
            let slots = value::slots(share).unwrap_or(0);
            let (mut own, mut without) = (Vec::new(), Vec::new());
            for (slot, item) in items {
                part.items += u64::from(item.count);
                match goods.renew(&item) {
                    Some(form) if slot < slots => own.push((slot, item.count, form)),
                    Some(form) => without.push((slot, item.count, form)),
                    None => {
                        unknown(slot);
                        let one = (slot, item.count, item.form);
                        part.left.push(value::pack_forms(item.version, &[one]));
                    }
                }
            }
            if !without.is_empty() {
                part.left.push(value::pack_forms(version, &without));
            }
            part.bytes = (!own.is_empty()).then(|| value::pack_forms(version, &own));
            return part;
        }
        Had::Bed(bed) => {
            part.bytes = Some(super::dress::pack_bed(&bed));
            return part;
        }
        Had::Number(number) => Value::<()>::Number(number),
        Had::Effects(all) => Value::Effects(all, 0.0),
    };
    part.bytes = (!is_default(share, &other)).then(|| value::pack_other(version, &other));
    part
}

impl Record {
    /// Puts sets into the record that come from elsewhere. `now` are the worlds of now.
    ///
    /// Sets that are there stay unless the import replaces them, and one the player carries is never
    /// touched. Changes for many players that are noted have to be done before: they mean what was there
    /// until now.
    pub fn bring(&mut self, brought: &Brought, import: Import, now: &Now<'_>) -> Bringing {
        let marks: Vec<_> = self.all(Field::IMPORT, Mark::read).collect();
        let own = marks.iter().find(|mark| mark.source == import.source);
        let nothing = |came| Bringing {
            came,
            is_fresh: false,
            sets: Vec::new(),
        };
        if brought.is_empty() {
            return nothing(Came::Nothing);
        }
        if own.is_some_and(|own| own.number == import.number) {
            return nothing(Came::Already);
        }
        if own.is_some_and(|own| own.has(PLAYED)) && !import.replaces {
            return nothing(Came::Played);
        }
        // Nobody has touched what the last one has brought, so it can start again.
        let brings = [
            Field::WEARS,
            Field::SET,
            Field::LAST,
            Field::IMPORT,
            Field::DONE,
        ];
        let is_untouched = self.fields.iter().all(|(field, _)| brings.contains(field));
        let starts_again =
            is_untouched && marks.len() == 1 && own.is_some_and(|own| own.has(FRESH));
        if starts_again {
            self.fields.retain(|(field, _)| *field == Field::DONE);
        }
        let is_fresh = self.fields.iter().all(|(field, _)| *field == Field::DONE);
        let live = if is_fresh {
            brought.live.clone()
        } else {
            self.belongs_now(now)
        };
        self.set_wears(&live);
        let is_live = |whose: Whose, share| {
            let all = live.iter().chain(&brought.live);
            // A set without a game mode is that of all of them.
            let mut own = all.filter(|(own, _)| {
                own.owner == whose.owner
                    && (own.mode == whose.mode || own.mode.is_none() || whose.mode.is_none())
            });
            own.any(|(_, shares)| shares.has(share))
        };
        let mut sets = self.open_sets();
        let mut counted = Vec::new();
        for ready in &brought.sets {
            let mut count = Counted {
                whose: ready.whose,
                before: 0,
                after: 0,
                is_live: false,
            };
            for part in &ready.shares {
                count.before += part.items;
                if is_live(ready.whose, part.share) {
                    count.is_live = true;
                } else if put(&mut sets, ready.whose, part, &brought.sets, import.replaces) {
                    count.after += part.items;
                }
            }
            counted.push(count);
        }
        sets.tidy(now);
        self.close_sets(sets);
        let is_there = |owner| {
            let mut live = live.iter().chain(&brought.live);
            live.any(|(whose, _)| whose.owner == owner)
        };
        for ready in &brought.sets {
            let owner = ready.whose.owner;
            if let Some(last) = &ready.last
                && !is_there(owner)
                && (import.replaces || self.last_location(owner).is_none())
            {
                self.set_last_location(owner, Some(last));
            }
        }
        self.retain(Field::IMPORT, Mark::read, |mark| {
            mark.source != import.source
        });
        let mark = Mark {
            source: import.source,
            number: import.number,
            flags: if is_fresh { FRESH } else { 0 },
        };
        self.add(Field::IMPORT, MOST_MARKS, mark.to_bytes());
        Bringing {
            came: Came::Yes,
            is_fresh,
            sets: counted,
        }
    }

    /// Whether an import has been here.
    pub fn has_import(&self, import: Import) -> bool {
        let mut marks = self.all(Field::IMPORT, Mark::read);
        marks.any(|mark| mark.source == import.source && mark.number == import.number)
    }

    /// Notes that the player is in the game, so what an import has brought is in use from now on.
    /// Answers whether that is new.
    pub fn play(&mut self) -> bool {
        let mut is_new = false;
        for (_, bytes) in self.fields.iter_mut().filter(|one| one.0 == Field::IMPORT) {
            if let Ok(mut mark) = Mark::read(&mut Bytes(bytes))
                && !mark.has(PLAYED)
            {
                mark.flags |= PLAYED;
                *bytes = mark.to_bytes().into();
                is_new = true;
            }
        }
        is_new
    }

    /// Whose sets the player carries, by what belongs into their world now: the groups can be new, and
    /// nobody has to change for that.
    fn belongs_now(&self, now: &Now<'_>) -> Vec<(Whose, Shares)> {
        let wears = self.wears();
        let Some(at) = self.at() else {
            return wears;
        };
        let wants = now.wants_then(&at);
        let mut out: Vec<(Whose, Shares)> = Vec::new();
        for (whose, shares) in wears {
            for share in shares.iter() {
                let owner = wants.owner(share).unwrap_or(whose.owner);
                let whose = Whose { owner, ..whose };
                let one = Shares::of(&[share]);
                match out.iter_mut().find(|(own, _)| *own == whose) {
                    Some((_, shares)) => *shares = *shares | one,
                    None => out.push((whose, one)),
                }
            }
        }
        out
    }
}

/// Puts a share into its set. Answers whether it did.
fn put(sets: &mut Sets, whose: Whose, part: &Part, all: &[Ready], replaces: bool) -> bool {
    if replaces {
        sets.drop_share(whose, part.share);
    } else if sets.has(whose, part.share) {
        return false;
    }
    let is_other = |ready: &&Ready| ready.whose.owner == whose.owner && ready.whose != whose;
    let others = all.iter().filter(is_other);
    let mut others = others.flat_map(|ready| &ready.shares);
    // Else the set of another game mode would be taken for it.
    let has_other = sets.has_other(whose.owner, part.share)
        || others.any(|other| other.share == part.share && other.bytes.is_some());
    if let Some(bytes) = &part.bytes {
        sets.put_share(whose, part.share, bytes.clone());
    } else if has_other {
        sets.put_share(whose, part.share, value::pack_default(part.share));
    }
    for left in &part.left {
        sets.put_left_once(whose, left);
    }
    true
}
