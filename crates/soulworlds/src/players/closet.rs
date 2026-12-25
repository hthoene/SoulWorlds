//! Items of players in the game that are more than a kind and a number, each with its stored form.
//!
//! To read an item from its stored form takes the server fifty times as long as to put it into a slot,
//! and to write it down twenty times as long. So both are kept as long as somebody is in the game:
//! what is put away is found by the server's own stamp of it, what is put on by its stored form.
//! Nothing depends on it. What is not here is read or written once more.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use soulkit_server::sdk::{ItemStack, Result};

/// So many of one player are kept: two full sets and some more.
const MOST: usize = 160;
/// So many of all players together. The server gives a plugin about a million.
const MOST_OF_ALL: usize = 30_000;

static ALL: AtomicUsize = AtomicUsize::new(0);

/// An item, and its stored form once somebody has needed it.
#[derive(Debug)]
pub struct Piece {
    pub stack: ItemStack,
    /// How many there are of it in this stack.
    pub count: u32,
    /// The server's number of its kind if it has nothing more to it.
    pub plain: Option<u32>,
    form: OnceLock<Noted>,
}

/// A stored form with its number, see [`mix`].
type Noted = (u64, Arc<[u8]>);

impl Piece {
    pub fn new(stack: ItemStack, count: u32) -> Self {
        Self {
            stack,
            count,
            plain: None,
            form: OnceLock::new(),
        }
    }

    /// One of a kind without anything special.
    pub fn plain(stack: ItemStack, count: u32, kind: u32) -> Self {
        let plain = Some(kind);
        Self {
            plain,
            ..Self::new(stack, count)
        }
    }

    /// One that was read from its stored form.
    pub fn read(stack: ItemStack, form: Option<Arc<[u8]>>) -> Result<Self> {
        let count = stack.count()?;
        let form = form.map(|form| (mix(&form), form));
        Ok(Self {
            form: form.map_or_else(OnceLock::new, OnceLock::from),
            ..Self::new(stack, count)
        })
    }

    /// The stored form.
    pub fn form(&self) -> Result<Arc<[u8]>> {
        if let Some((_, form)) = self.form.get() {
            return Ok(Arc::clone(form));
        }
        let form: Arc<[u8]> = self.stack.to_nbt()?.into();
        let (_, form) = self.form.get_or_init(|| (mix(&form), form));
        Ok(Arc::clone(form))
    }
}

/// Those of one player.
#[derive(Debug, Default)]
pub struct Closet {
    by_stamp: HashMap<u64, Arc<Piece>>,
    by_form: HashMap<u64, Arc<Piece>>,
    /// How many of all it takes.
    count: usize,
}

impl Closet {
    /// The one that is the same as this one, if it is known.
    pub fn same(&self, stamp: u64, stack: &ItemStack) -> Option<Arc<Piece>> {
        let piece = self.by_stamp.get(&stamp)?;
        // Somebody could have made another one with the same stamp.
        let is_same = piece.stack.same(stack).unwrap_or(false);
        is_same.then(|| Arc::clone(piece))
    }

    /// The one with this stored form.
    pub fn formed(&self, form: &[u8]) -> Option<Arc<Piece>> {
        let piece = self.by_form.get(&mix(form))?;
        let own = piece.form.get();
        let is_same = own.is_some_and(|(_, own)| **own == *form);
        is_same.then(|| Arc::clone(piece))
    }

    /// Notes one under its stored form.
    pub fn keep(&mut self, piece: &Arc<Piece>) {
        if let Some((number, _)) = piece.form.get()
            && self.has_room()
        {
            self.by_form.insert(*number, Arc::clone(piece));
            self.count_again();
        }
    }

    /// Notes one that lies in a slot now, under the stamp the server has for it there.
    pub fn stamp(&mut self, stamp: u64, piece: &Arc<Piece>) {
        // 0: the server has none at the moment.
        if stamp != 0 && self.has_room() {
            self.by_stamp.insert(stamp, Arc::clone(piece));
            self.count_again();
        }
    }

    /// Lets go of all but these if there are many.
    pub fn tidy(&mut self, used: impl IntoIterator<Item = Arc<Piece>>) {
        if self.by_stamp.len().max(self.by_form.len()) <= MOST {
            return;
        }
        let used: Vec<_> = used.into_iter().collect();
        let is_used = |piece: &Arc<Piece>| used.iter().any(|own| Arc::ptr_eq(own, piece));
        self.by_stamp.retain(|_, piece| is_used(piece));
        self.by_form.retain(|_, piece| is_used(piece));
        self.count_again();
    }

    fn has_room(&self) -> bool {
        ALL.load(Ordering::Relaxed) < MOST_OF_ALL && self.count < 4 * MOST
    }

    fn count_again(&mut self) {
        let now = self.by_stamp.len() + self.by_form.len();
        if now > self.count {
            ALL.fetch_add(now - self.count, Ordering::Relaxed);
        } else {
            ALL.fetch_sub(self.count - now, Ordering::Relaxed);
        }
        self.count = now;
    }
}

impl Drop for Closet {
    fn drop(&mut self) {
        ALL.fetch_sub(self.count, Ordering::Relaxed);
    }
}

/// A number for some bytes. Whoever finds two with the same only makes their own change slower.
fn mix(bytes: &[u8]) -> u64 {
    let (whole, rest) = bytes.as_chunks::<8>();
    let mut last = [0; 8];
    last[..rest.len()].copy_from_slice(rest);
    let all = whole.iter().chain([&last]);
    let mixed = all.fold(bytes.len() as u64, |number, chunk| {
        let number = number ^ u64::from_le_bytes(*chunk);
        number.wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    });
    mixed ^ mixed >> 32
}
