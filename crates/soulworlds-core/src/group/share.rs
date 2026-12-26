//! What belongs to a player, divided into shares. A new one is a line in [`SHARES`].

use std::fmt;
use std::ops::{BitAnd, BitOr, Sub};

use soulkit::message::Message;

/// One of them. The number is that of its bit and stands in the records of players, so it never
/// changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Share {
    /// The hotbar and the slots above it.
    InventoryContents = 0,
    /// The off hand.
    OffHand = 1,
    /// What is worn.
    ArmorContents = 2,
    /// The ender chest.
    EnderChest = 3,
    /// Health.
    HitPoints = 4,
    /// The most health one can have, without what items and effects add.
    MaxHitPoints = 5,
    /// The breath that is left.
    RemainingAir = 6,
    /// The most breath one can have.
    MaximumAir = 7,
    /// How far one has fallen.
    FallDistance = 8,
    /// How long one still burns.
    FireTicks = 9,
    /// The bar of food.
    FoodLevel = 10,
    /// What is used up before the bar.
    Saturation = 11,
    /// What is used up before that.
    Exhaustion = 12,
    /// The progress to the next level.
    Xp = 13,
    /// The level.
    Lvl = 14,
    /// All experience together, the score.
    TotalXp = 15,
    /// Effects.
    PotionEffects = 16,
    /// The respawn point.
    BedSpawn = 17,
    /// Where one was last.
    LastLocation = 18,
}

/// Its names, the first one for files, and whether it is there only once it is switched on.
type Row = (Share, &'static [&'static str], bool);

/// The names are those the documentation of the original gives, so that its commands and files work.
const SHARES: &[Row] = &[
    (Share::InventoryContents, &["inventory_contents"], false),
    (Share::OffHand, &["off_hand", "shield"], false),
    (Share::ArmorContents, &["armor_contents", "armor"], false),
    (Share::EnderChest, &["ender_chest"], false),
    (Share::HitPoints, &["hit_points", "hp", "hitpoints"], false),
    (
        Share::MaxHitPoints,
        &["max_hit_points", "maxhealth", "maxhp", "maxhitpoints"],
        false,
    ),
    (Share::RemainingAir, &["remaining_air"], false),
    (Share::MaximumAir, &["maximum_air"], false),
    (Share::FallDistance, &["fall_distance", "falling"], false),
    (Share::FireTicks, &["fire_ticks", "fire", "burning"], false),
    (Share::FoodLevel, &["food_level", "food"], false),
    (Share::Saturation, &["saturation", "sat"], false),
    (Share::Exhaustion, &["exhaustion", "exhaust", "exh"], false),
    (Share::Xp, &["xp"], false),
    (Share::Lvl, &["lvl"], false),
    (Share::TotalXp, &["total_xp"], false),
    (
        Share::PotionEffects,
        &["potion_effects", "potion", "potions"],
        false,
    ),
    (
        Share::BedSpawn,
        &["bed_spawn", "bedspawn", "bed", "beds", "bedspawns"],
        false,
    ),
    (
        Share::LastLocation,
        &["last_location", "loc", "location", "pos", "position"],
        true,
    ),
];

/// Several under one name. The larger ones come first, so that a list becomes short.
const BUNDLES: &[(&[&str], Shares)] = &[
    (&["all", "*", "everything"], Shares::ALL),
    (
        &["stats"],
        // Not the respawn point, as in the original's list of shares.
        Shares::of(&[
            Share::HitPoints,
            Share::MaxHitPoints,
            Share::RemainingAir,
            Share::MaximumAir,
            Share::FallDistance,
            Share::FireTicks,
            Share::FoodLevel,
            Share::Saturation,
            Share::Exhaustion,
            Share::Xp,
            Share::Lvl,
            Share::TotalXp,
            Share::PotionEffects,
        ]),
    ),
    (
        &["health"],
        Shares::of(&[
            Share::HitPoints,
            Share::MaxHitPoints,
            Share::RemainingAir,
            Share::MaximumAir,
            Share::FallDistance,
            Share::FireTicks,
        ]),
    ),
    (
        &["inventory", "inv", "inventories"],
        Shares::of(&[
            Share::InventoryContents,
            Share::OffHand,
            Share::ArmorContents,
            Share::EnderChest,
        ]),
    ),
    (
        &["hunger"],
        Shares::of(&[Share::FoodLevel, Share::Saturation, Share::Exhaustion]),
    ),
    (
        &["experience", "exp", "level"],
        Shares::of(&[Share::Xp, Share::Lvl, Share::TotalXp]),
    ),
    (
        &["air", "breath"],
        Shares::of(&[Share::RemainingAir, Share::MaximumAir]),
    ),
];

/// Those of the original that cannot be had yet, with their other names.
const LATER: &[&str] = &[
    "economy",
    "money",
    "econ",
    "cash",
    "balance",
    "recipes",
    "advancements",
    "game_statistics",
];

/// A set of them.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Shares(u32);

impl Share {
    /// All of them.
    pub fn all() -> impl Iterator<Item = Self> {
        SHARES.iter().map(|(share, ..)| *share)
    }

    /// The name in files and commands.
    pub fn name(self) -> &'static str {
        self.row().map_or("", |(_, names, _)| names[0])
    }

    /// Whether it does nothing until it is switched on.
    pub fn is_optional(self) -> bool {
        self.row().is_some_and(|(.., is_optional)| *is_optional)
    }

    /// The one with this number.
    pub fn numbered(number: u8) -> Option<Self> {
        Self::all().find(|share| *share as u8 == number)
    }

    /// The one with this name, without bundles.
    pub fn named(name: &str) -> Option<Self> {
        let is_it = |(_, names, _): &&Row| has(names, name);
        SHARES.iter().find(is_it).map(|(share, ..)| *share)
    }

    fn row(self) -> Option<&'static Row> {
        SHARES.iter().find(|(share, ..)| *share == self)
    }
}

fn has(names: &[&str], name: &str) -> bool {
    names.iter().any(|own| own.eq_ignore_ascii_case(name))
}

impl Shares {
    /// None.
    pub const NONE: Self = Self(0);
    /// Every one, also those that have to be switched on.
    pub const ALL: Self = Self((1 << (Share::LastLocation as u32 + 1)) - 1);

    /// These.
    pub const fn of(shares: &[Share]) -> Self {
        let (mut bits, mut at) = (0, 0);
        while at < shares.len() {
            bits |= 1 << shares[at] as u32;
            at += 1;
        }
        Self(bits)
    }

    /// Those that are there without being switched on.
    pub fn usual() -> Self {
        Share::all().filter(|share| !share.is_optional()).collect()
    }

    /// From a record. Those of a later version are left out.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    /// For a record.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Whether this one is in it.
    pub const fn has(self, share: Share) -> bool {
        self.0 & 1 << share as u32 != 0
    }

    /// Whether there is none.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Each of them.
    pub fn iter(self) -> impl Iterator<Item = Share> {
        Share::all().filter(move |share| self.has(*share))
    }

    /// Reads names. One with a minus in front is taken out of what stands before it; if the first one
    /// has a minus, it is taken out of all.
    pub fn read<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Self, Message> {
        let mut found = Self::NONE;
        for (at, name) in names.into_iter().enumerate() {
            let name = name.trim();
            let (is_out, name) = match name.strip_prefix('-') {
                Some(name) => (true, name.trim()),
                None => (false, name),
            };
            let bundle = BUNDLES.iter().find(|(names, _)| has(names, name));
            let bundle = bundle.map(|(_, shares)| *shares);
            let one = || Share::named(name).map(|share| Self::of(&[share]));
            let Some(shares) = bundle.or_else(one) else {
                let why = if has(LATER, name) {
                    "group.share.later"
                } else {
                    "group.share.unknown"
                };
                return Err(Message::new(why).arg(name));
            };
            found = match (is_out, at) {
                (true, 0) => Self::ALL - shares,
                (true, _) => found - shares,
                (false, _) => found | shares,
            };
        }
        Ok(found)
    }

    /// The names there are, those for several first.
    pub fn words() -> impl Iterator<Item = &'static str> {
        let several = BUNDLES.iter().map(|(names, _)| names[0]);
        several.chain(Share::all().map(Share::name))
    }

    /// The shortest list of names that reads as these.
    pub fn names(self) -> Vec<String> {
        let missing = Self::ALL - self;
        if missing.iter().count() <= 4 {
            let missing = missing.iter().map(|share| format!("-{}", share.name()));
            return std::iter::once("all".to_owned()).chain(missing).collect();
        }
        self.plain_names()
    }

    /// Names that read as these, each one of [`words`](Self::words).
    pub fn plain_names(self) -> Vec<String> {
        let (mut left, mut names) = (self, Vec::new());
        for (words, shares) in BUNDLES {
            if left & *shares == *shares {
                names.push(words[0].to_owned());
                left = left - *shares;
            }
        }
        names.extend(left.iter().map(|share| share.name().to_owned()));
        names
    }
}

impl BitOr for Shares {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitAnd for Shares {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl Sub for Shares {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

impl FromIterator<Share> for Shares {
    fn from_iter<I: IntoIterator<Item = Share>>(shares: I) -> Self {
        let bits = shares
            .into_iter()
            .fold(0, |bits, share| bits | 1 << share as u32);
        Self(bits)
    }
}

impl fmt::Debug for Shares {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Rng;

    use super::*;

    #[test]
    fn a_list_of_names_reads_as_what_it_was_written_from() {
        let mut random = Rng::new(3);
        for _ in 0..2000 {
            let shares = Shares::from_bits(random.below(1 << 19));
            let names = shares.names();
            let read = Shares::read(names.iter().map(String::as_str));
            assert_eq!(read, Ok(shares), "{names:?}");
        }
        assert_eq!(Shares::ALL.iter().count(), SHARES.len());
        for share in Share::all() {
            assert_eq!(Share::numbered(share as u8), Some(share));
        }
    }

    #[test]
    fn names_are_read_as_the_original_writes_them() {
        let read = |text: &str| Shares::read(text.split(','));
        let last = Shares::of(&[Share::LastLocation]);
        assert_eq!(read("all,-last_location"), Ok(Shares::ALL - last));
        assert_eq!(read("-loc"), Ok(Shares::ALL - last));
        assert_eq!(read("*"), Ok(Shares::ALL));
        assert_eq!(
            read("Inventory, -armor").unwrap().names(),
            ["inventory_contents", "off_hand", "ender_chest"]
        );
        assert!(!read("stats").unwrap().has(Share::BedSpawn));
        assert!(read("economy").is_err() && read("nonsense").is_err() && read("").is_err());
    }
}
