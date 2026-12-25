//! Which portal a block belongs to. Asked for every player who has reached another block, so
//! nearly every answer is "none here", and that has to be quick.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;

use soulkit::pos::{BlockPos, ChunkPos};

use super::filling::breaks_purple;
use super::{Filling, Portal};

/// Portals over more chunks are not in the table, but looked at every time.
const MOST_CHUNKS: u64 = 1024;

/// Nobody is that fast; whoever was sent somewhere has not been in between.
const MOST_STEPS: f64 = 64.0;

/// The portals of a loaded world.
#[derive(Debug)]
pub struct Table {
    /// By name.
    portals: Box<[Arc<Portal>]>,
    /// Between which chunks those lie that are in the table: the lowest and the highest.
    around: [ChunkPos; 2],
    /// Where in `lists` the portals of a chunk are, and how many.
    chunks: HashMap<ChunkPos, [u32; 2], BuildHasherDefault<Mix>>,
    lists: Box<[u32]>,
    /// Those over too many chunks.
    large: Box<[u32]>,
}

/// Two coordinates made one number. Nobody outside chooses them so that many meet: whoever makes
/// portals is an operator.
#[derive(Default)]
struct Mix(u64);

impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_i32(i32::from(*byte));
        }
    }

    #[inline]
    fn write_i32(&mut self, number: i32) {
        // A large odd number spreads neighbours over all bits.
        let number = u64::from(number.cast_unsigned());
        self.0 = (self.0.rotate_left(32) ^ number).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "no world is that large, and a cast stops at the limits"
)]
const fn block([x, y, z]: [f64; 3]) -> BlockPos {
    BlockPos::new(x.floor() as i32, y.floor() as i32, z.floor() as i32)
}

const fn chunk(block: BlockPos) -> ChunkPos {
    ChunkPos::new(block.x >> 4, block.z >> 4)
}

impl Table {
    /// The table of these portals, which all lie in the same world.
    pub fn new(portals: Vec<Arc<Portal>>) -> Self {
        let mut found: HashMap<ChunkPos, Vec<u32>> = HashMap::new();
        let mut large = Vec::new();
        for (at, portal) in (0..).zip(&portals) {
            let [low, high] = [portal.area.min().section(), portal.area.max().section()];
            let across = |low: i32, high: i32| u64::from(high.abs_diff(low)) + 1;
            if across(low.x, high.x) * across(low.z, high.z) > MOST_CHUNKS {
                large.push(at);
                continue;
            }
            for chunk in portal.area.chunks() {
                found.entry(chunk).or_default().push(at);
            }
        }
        let mut around = [
            ChunkPos::new(i32::MAX, i32::MAX),
            ChunkPos::new(i32::MIN, i32::MIN),
        ];
        let mut chunks =
            HashMap::with_capacity_and_hasher(found.len(), BuildHasherDefault::default());
        let mut lists = Vec::new();
        for (chunk, own) in found {
            let [low, high] = &mut around;
            *low = ChunkPos::new(low.x.min(chunk.x), low.z.min(chunk.z));
            *high = ChunkPos::new(high.x.max(chunk.x), high.z.max(chunk.z));
            let count = |list: &[u32]| u32::try_from(list.len()).unwrap_or(u32::MAX);
            chunks.insert(chunk, [count(&lists), count(&own)]);
            lists.extend(own);
        }
        Self {
            portals: portals.into(),
            around,
            chunks,
            lists: lists.into(),
            large: large.into(),
        }
    }

    /// Whether it was made of exactly these.
    pub fn is_of(&self, portals: &[Arc<Portal>]) -> bool {
        let same = |(one, other): (&Arc<Portal>, &Arc<Portal>)| Arc::ptr_eq(one, other);
        self.portals.len() == portals.len() && self.portals.iter().zip(portals).all(same)
    }

    /// All of them, by name.
    pub fn portals(&self) -> &[Arc<Portal>] {
        &self.portals
    }

    /// The portals a block belongs to, by name but for very large ones, which come last.
    #[inline]
    pub fn at(&self, block: BlockPos) -> impl Iterator<Item = &Arc<Portal>> {
        self.among(self.near(chunk(block)), block)
    }

    /// Those of a chunk's list, and of the very large ones, that a block belongs to.
    #[inline]
    fn among<'a>(
        &'a self,
        near: &'a [u32],
        block: BlockPos,
    ) -> impl Iterator<Item = &'a Arc<Portal>> {
        let all = near.iter().chain(&*self.large);
        let all = all.filter_map(|at| self.portals.get(*at as usize));
        all.filter(move |portal| portal.area.contains(block))
    }

    #[inline]
    fn near(&self, chunk: ChunkPos) -> &[u32] {
        let [low, high] = self.around;
        let is_inside = (low.x..=high.x).contains(&chunk.x) && (low.z..=high.z).contains(&chunk.z);
        let found = is_inside.then(|| self.chunks.get(&chunk)).flatten();
        let list = found.and_then(|[start, count]| {
            let start = *start as usize;
            self.lists.get(start..start + *count as usize)
        });
        list.unwrap_or_default()
    }

    /// The portal somebody enters who comes from one block to another. Whoever was in it already
    /// does not enter it.
    #[inline]
    pub fn entered(&self, from: BlockPos, to: BlockPos) -> Option<&Arc<Portal>> {
        self.at(to).find(|portal| !portal.area.contains(from))
    }

    /// The first portal on the way from one place to another in a tick. Whoever flies fast has
    /// left a thin one again by the end of it.
    #[inline]
    pub fn passed(&self, from: [f64; 3], to: [f64; 3]) -> Option<&Arc<Portal>> {
        let (mut last, end) = (block(from), block(to));
        if last == end {
            return None;
        }
        let far = [0, 1, 2].map(|axis| (to[axis] - from[axis]).abs());
        let far = far.into_iter().fold(0.0, f64::max);
        if far <= 1.0 {
            return self.entered(last, end);
        }
        // No portal in any chunk the way can touch, as nearly always.
        let [start, stop] = [chunk(last), chunk(end)];
        let touched = [
            start,
            stop,
            ChunkPos::new(start.x, stop.z),
            ChunkPos::new(stop.x, start.z),
        ];
        let is_free = |chunk: &ChunkPos| self.near(*chunk).is_empty();
        if far <= 16.0 && self.large.is_empty() && touched.iter().all(is_free) {
            return None;
        }
        // Twice for each block, so that corners count nearly always.
        let steps = (far * 2.0).ceil().min(MOST_STEPS);
        let mut near = (chunk(last), self.near(chunk(last)));
        let mut step = 0.0;
        while step < steps {
            step += 1.0;
            let next = [0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * step / steps);
            let next = block(next);
            if next == last {
                continue;
            }
            // The table is asked once for each chunk on the way.
            if chunk(next) != near.0 {
                near = (chunk(next), self.near(chunk(next)));
            }
            let mut here = self.among(near.1, next);
            if let Some(portal) = here.find(|portal| !portal.area.contains(last)) {
                return Some(portal);
            }
            last = next;
        }
        None
    }

    /// Whether purple blocks of a portal would go because this block next to them changes.
    pub fn breaks_purple(&self, block: BlockPos) -> bool {
        // Portals are listed by their own chunks, and the block may lie in the one beside.
        let sides = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];
        let chunks = sides.map(|(x, z)| ChunkPos::new((block.x + x) >> 4, (block.z + z) >> 4));
        let near = chunks.iter().flat_map(|chunk| self.near(*chunk));
        let mut all = near
            .chain(&*self.large)
            .filter_map(|at| self.portals.get(*at as usize));
        all.any(|portal| {
            portal.filling == Some(Filling::Nether) && breaks_purple(&portal.area, block)
        })
    }

    /// Whether something that is no player goes through one of them.
    pub fn takes_beings(&self) -> bool {
        self.portals
            .iter()
            .any(|one| one.rules.teleport_non_players)
    }

    /// Whether one of them is filled so.
    pub fn is_filled(&self, is_so: impl Fn(Filling) -> bool) -> bool {
        self.portals
            .iter()
            .any(|one| one.filling.is_some_and(&is_so))
    }
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockBox;
    use soulkit::testing::Rng;

    use super::*;
    use crate::name::Key;
    use crate::view::View;

    fn portal(name: &str, a: [i32; 3], b: [i32; 3]) -> Arc<Portal> {
        let [a, b] = [a, b].map(|[x, y, z]| BlockPos::new(x, y, z));
        let world = Key::parse("arena").unwrap();
        Arc::new(Portal::new(
            name,
            world,
            BlockBox::new(a, b),
            &View::default(),
        ))
    }

    fn names<'a>(all: impl Iterator<Item = &'a Arc<Portal>>) -> Vec<String> {
        all.map(|portal| portal.name.to_string()).collect()
    }

    #[test]
    fn one_enters_once_also_over_the_border_of_a_chunk() {
        let table = Table::new(vec![portal("a", [14, 64, 0], [17, 66, 0])]);
        let entered = |from: [i32; 3], to: [i32; 3]| {
            let [from, to] = [from, to].map(|[x, y, z]| BlockPos::new(x, y, z));
            names(table.entered(from, to).into_iter())
        };
        assert_eq!(entered([14, 64, 1], [14, 64, 0]), ["a"]);
        assert_eq!(entered([17, 64, -1], [17, 66, 0]), ["a"]);
        assert_eq!(entered([15, 64, 0], [16, 64, 0]), [""; 0]);
        assert_eq!(entered([17, 64, 0], [18, 64, 0]), [""; 0]);
        assert_eq!(entered([14, 67, 1], [14, 67, 0]), [""; 0]);
    }

    #[test]
    fn purple_blocks_go_with_what_is_above_below_and_beside_them() {
        let mut purple = Portal::clone(&portal("a", [16, 64, 0], [18, 66, 0]));
        purple.filling = Some(Filling::Nether);
        let table = Table::new(vec![Arc::new(purple)]);
        let breaks = |x, y, z| table.breaks_purple(BlockPos::new(x, y, z));
        assert!(breaks(15, 64, 0) && breaks(19, 66, 0) && breaks(17, 63, 0) && breaks(17, 67, 0));
        assert!(breaks(17, 65, 0));
        assert!(!breaks(17, 65, 1) && !breaks(15, 63, 0) && !breaks(14, 64, 0));
        let empty = Table::new(vec![portal("a", [16, 64, 0], [18, 66, 0])]);
        assert!(!empty.breaks_purple(BlockPos::new(17, 67, 0)));
    }

    #[test]
    fn whoever_flies_fast_is_not_missed() {
        let table = Table::new(vec![portal("a", [0, 60, 10], [4, 70, 10])]);
        let passed = |from, to| names(table.passed(from, to).into_iter());
        assert_eq!(passed([2.5, 64.0, 8.0], [2.5, 63.0, 12.5]), ["a"]);
        assert_eq!(passed([2.5, 64.0, 9.9], [2.5, 64.0, 10.1]), ["a"]);
        assert_eq!(passed([2.5, 64.0, 10.1], [2.5, 64.0, 13.0]), [""; 0]);
        assert_eq!(passed([9.5, 64.0, 8.0], [9.5, 64.0, 12.0]), [""; 0]);
    }

    #[test]
    fn it_finds_what_looking_at_all_finds() {
        let mut random = Rng::new(5);
        let mut spot = |most: u32| {
            [(); 3].map(|()| {
                i32::try_from(random.below(most)).unwrap() - i32::try_from(most / 2).unwrap()
            })
        };
        let mut portals: Vec<_> = (0..60)
            .map(|at| {
                let start = spot(400);
                let size = spot(60);
                let end = [0, 1, 2].map(|axis| start[axis] + size[axis]);
                portal(&format!("p{at:02}"), start, end)
            })
            .collect();
        portals.push(portal("z", [-9000, -20, -9000], [9000, 20, 9000]));
        let table = Table::new(portals.clone());
        assert_eq!(table.large.len(), 1);
        for _ in 0..5000 {
            let [x, y, z] = spot(600);
            let block = BlockPos::new(x, y, z);
            let all = portals.iter().filter(|portal| portal.area.contains(block));
            assert_eq!(names(table.at(block)), names(all), "{block:?}");
        }
    }

    #[test]
    fn a_table_without_portals_is_empty() {
        let table = Table::new(Vec::new());
        for x in [i32::MIN, 0, i32::MAX] {
            assert_eq!(table.at(BlockPos::new(x, 0, x)).count(), 0);
        }
    }
}
