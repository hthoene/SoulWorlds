//! What a portal is filled with.

use soulkit::pos::{BlockBox, BlockPos};

/// What stands in the blocks of a portal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filling {
    /// The purple blocks of Nether portals.
    Nether,
    /// Water.
    Water,
    /// Lava.
    Lava,
}

impl Filling {
    /// All, by the words files and answers use.
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Nether, "nether"),
        (Self::Water, "water"),
        (Self::Lava, "lava"),
    ];

    /// Its word.
    pub fn word(self) -> &'static str {
        let own = Self::ALL.iter().find(|(filling, _)| *filling == self);
        own.map_or("", |(_, word)| word)
    }

    /// The filling with this word.
    pub fn find(word: &str) -> Option<Self> {
        let own = Self::ALL.iter().find(|(_, own)| *own == word);
        own.map(|(filling, _)| *filling)
    }

    /// Whether purple blocks of a portal of this shape stand along the z axis, not along x.
    const fn is_along_z(area: &BlockBox) -> bool {
        let [x, _, z] = area.size();
        x < z
    }

    /// The state of the block for a portal of this shape. Purple blocks face the way one goes
    /// through.
    pub fn state(self, area: &BlockBox) -> &'static str {
        match self {
            Self::Nether if Self::is_along_z(area) => "minecraft:nether_portal[axis=z]",
            Self::Nether => "minecraft:nether_portal[axis=x]",
            Self::Water => "minecraft:water",
            Self::Lava => "minecraft:lava",
        }
    }
}

/// Whether purple blocks in this box would go if the block changes: they look at what is above,
/// below and beside them, not at what is in front.
pub(super) fn breaks_purple(area: &BlockBox, block: BlockPos) -> bool {
    let BlockPos { x, y, z } = block;
    let beside = |by| {
        if Filling::is_along_z(area) {
            BlockPos::new(x, y, z + by)
        } else {
            BlockPos::new(x + by, y, z)
        }
    };
    let above = |by| BlockPos::new(x, y + by, z);
    [above(-1), above(1), beside(-1), beside(1)]
        .iter()
        .any(|next| area.contains(*next))
}

/// Splits a box into pieces that each lie in one section, so that a piece is quickly set.
pub fn pieces(area: BlockBox) -> impl Iterator<Item = BlockBox> + Send {
    let (min, max) = (area.min(), area.max());
    let sections = |low: i32, high: i32| (low >> 4)..=(high >> 4);
    let part = |section: i32, low: i32, high: i32| {
        let start = section << 4;
        [start.max(low), start.saturating_add(15).min(high)]
    };
    sections(min.x, max.x).flat_map(move |x| {
        let [west, east] = part(x, min.x, max.x);
        sections(min.z, max.z).flat_map(move |z| {
            let [north, south] = part(z, min.z, max.z);
            sections(min.y, max.y).map(move |y| {
                let [low, high] = part(y, min.y, max.y);
                BlockBox::new(
                    BlockPos::new(west, low, north),
                    BlockPos::new(east, high, south),
                )
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_are_the_whole_box_once() {
        let area = BlockBox::new(BlockPos::new(-17, -3, 5), BlockPos::new(16, 20, 40));
        let all: Vec<_> = pieces(area).collect();
        assert_eq!(all.iter().map(BlockBox::volume).sum::<u64>(), area.volume());
        for (at, piece) in all.iter().enumerate() {
            assert_eq!(piece.min().section(), piece.max().section());
            assert!(
                all[..at]
                    .iter()
                    .all(|other| other.intersection(piece).is_none())
            );
            assert_eq!(area.intersection(piece), Some(*piece));
        }
    }

    #[test]
    fn purple_blocks_stand_along_the_frame() {
        let state = |x, z| {
            let area = BlockBox::new(BlockPos::new(0, 0, 0), BlockPos::new(x, 3, z));
            Filling::Nether.state(&area)
        };
        assert!(state(2, 0).ends_with("[axis=x]") && state(0, 2).ends_with("[axis=z]"));
        for (filling, word) in Filling::ALL {
            assert_eq!((Filling::find(word), filling.word()), (Some(filling), word));
        }
    }
}
