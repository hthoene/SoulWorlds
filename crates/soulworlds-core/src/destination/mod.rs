//! Where somebody can go, as commands, portals, signs and settings write it: `arena`, `w:arena:se`,
//! `a:hub`, `e:arena:10,64,-3`.
//!
//! A new kind is one file here plus its line in [`KINDS`].

mod anchor;
mod cannon;
mod exact;
mod last;
mod place;
mod player;
mod portal;
mod respawn;
mod world;

use std::fmt;
use std::sync::Arc;

use soulkit::message::Message;

pub use place::{Place, Wanted};
pub use respawn::own_respawn;
pub use world::spawn_of;

use crate::name::Key;
use crate::view::View;

/// A place to go to, read and checked as far as that is possible without the one who goes.
pub trait Destination: fmt::Debug + Send + Sync {
    /// The word of its kind, which is also the last part of the permission, such as `w`.
    fn kind(&self) -> &'static str;

    /// What permissions call this one, such as the name of the world.
    fn name(&self, view: &View) -> String;

    /// Where it is for somebody now, or why there is no way.
    fn resolve(&self, around: &dyn Around) -> Result<Target, Message>;
}

/// A destination that has been read. Cheap to clone.
pub type Read = Arc<dyn Destination>;

/// What finding a place takes to know about the one who goes and about others.
pub trait Around {
    /// The worlds.
    fn view(&self) -> &View;

    /// Where the one who goes is; `None` without a body.
    fn here(&self) -> Option<Place>;

    /// Where somebody in the game is whom the one who asks can see.
    fn player(&self, name: &str) -> Option<Place>;

    /// The respawn point of a player by name, who need not be in the game, or of the one who goes.
    /// `None` if they have none. May wait, so it is asked for beside the tick only.
    fn respawn(&self, name: Option<&str>) -> Option<Respawn>;

    /// Where the one who goes was last in a world or its group, if it remembers that.
    fn last(&self, world: &Key) -> Option<Place>;
}

/// What reading a destination takes to know.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    /// The worlds, anchors and portals.
    pub view: &'a View,
    /// The key of a loaded world SoulWorlds does not know.
    pub loaded: &'a dyn Fn(&str) -> Option<Key>,
}

/// Where a way ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The world.
    pub world: Key,
    /// Where in it.
    pub spot: Spot,
    /// Whether it is meant to the very block, so that no safe place is looked for unless the
    /// setting `teleport.check-exact` wants it.
    pub is_exact: bool,
    /// How they move once they are there, in blocks per tick.
    pub thrown: Option<[f64; 3]>,
    /// Whether a bed or respawn anchor has to stand there that lets somebody respawn.
    pub needs_bed: bool,
}

/// Where somebody respawns.
#[derive(Clone, Debug, PartialEq)]
pub struct Respawn {
    /// The block of the bed or anchor, or the place itself.
    pub place: Place,
    /// Whether it counts without a bed or anchor.
    pub is_forced: bool,
}

/// A place in a world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// The spawn, perhaps looking in this direction instead of its own.
    Spawn {
        /// Degrees around the vertical axis.
        yaw: Option<f32>,
    },
    /// A place of its own.
    At {
        /// The coordinates.
        at: [f64; 3],
        /// How far down one looks, in degrees.
        pitch: f32,
        /// The direction one looks, in degrees.
        yaw: f32,
    },
}

/// A kind of destinations.
#[derive(Clone, Copy)]
pub struct Kind {
    /// The words in front of the colon. The first one is that of [`Destination::kind`].
    pub words: &'static [&'static str],
    /// Reads what stands behind the colon.
    read: fn(&str, &Reader<'_>) -> Result<Read, Message>,
    /// What can stand behind the colon.
    suggest: fn(&Offer<'_>) -> Vec<String>,
}

/// What suggestions are made of.
#[derive(Clone, Copy, Debug)]
pub struct Offer<'a> {
    /// The worlds the sender may see, as they are typed.
    pub worlds: &'a [String],
    /// The anchors.
    pub anchors: &'a [String],
    /// The portals.
    pub portals: &'a [String],
    /// Everybody in the game the sender can see.
    pub players: &'a [String],
    /// The block the sender is in.
    pub here: Option<[i32; 3]>,
}

/// All kinds. The first one is meant without a word.
pub const KINDS: &[Kind] = &[
    world::KIND,
    anchor::KIND,
    exact::KIND,
    player::KIND,
    portal::KIND,
    cannon::KIND,
    respawn::KIND,
    last::KIND,
];

impl fmt::Debug for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Kind").field(&self.words).finish()
    }
}

impl fmt::Debug for Reader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader").finish_non_exhaustive()
    }
}

impl Kind {
    /// Everything of this kind that can be typed, with its word.
    pub fn offers(&self, offer: &Offer<'_>) -> impl Iterator<Item = String> + use<> {
        let word = self.words.first().copied().unwrap_or_default();
        let all = (self.suggest)(offer).into_iter();
        all.map(move |one| format!("{word}:{one}"))
    }
}

impl Reader<'_> {
    /// Reads a destination, or says what is wrong with it.
    pub fn read(&self, text: &str) -> Result<Read, Message> {
        if let Some((word, rest)) = text.split_once(':') {
            let is_meant =
                |kind: &&Kind| kind.words.iter().any(|own| own.eq_ignore_ascii_case(word));
            if let Some(kind) = KINDS.iter().find(is_meant) {
                return (kind.read)(rest, self);
            }
        }
        (world::KIND.read)(text, self)
    }

    /// The world a text means, also one that is only loaded.
    pub(crate) fn world(&self, text: &str) -> Result<Key, Message> {
        let known = self.view.find(text).map(|world| world.entry.key.clone());
        known
            .or_else(|| (self.loaded)(text))
            .ok_or_else(|| Message::new("travel.no-world").arg(text))
    }
}

/// What permissions call a world.
fn world_name(view: &View, key: &Key) -> String {
    let world = view.get(key);
    world.map_or_else(
        || key.short().to_owned(),
        |world| world.entry.name.to_string(),
    )
}

#[cfg(test)]
mod tests;
