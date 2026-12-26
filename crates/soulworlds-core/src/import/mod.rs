//! Moving over from Multiverse: what its files say becomes worlds, anchors, links, portals, groups and
//! settings of ours. Its files are only read.
//!
//! ```mermaid
//! flowchart LR
//!     open["Old::open reads the files"] --> look["Old::look compares with the disk"]
//!     look --> fill["Old::fill changes a view"] --> settings["Old::settings"]
//! ```
//!
//! `fill` and `settings` ask nobody for anything. Whoever only wants to know what would happen has them
//! change a copy. What is there already stays, so the same import can run any number of times.
//!
//! | Module | For |
//! |---|---|
//! | `old` | the folders, and which world a name means |
//! | `worlds` | `worlds.yml` |
//! | `places` | `anchors.yml` and `links.yml` |
//! | `portals`, `groups` | the files of the same names |
//! | `options` | every `config.yml` |
//! | `players` | what players have had |
//! | `unfinished` | an import of players that goes on at the next start |
//! | `waiting` | what can only be done once a world is loaded |
//!
//! Whatever does not come over is told as a [`Problem`](soulkit::files::Problem) with its file, line and
//! the reason.

mod groups;
mod old;
mod options;
mod places;
pub mod players;
mod portals;
#[cfg(test)]
mod tests;
mod unfinished;
mod waiting;
mod worlds;

pub use old::{Ground, Grounds, Old, find};
pub use options::changed;
pub use unfinished::Unfinished;
pub use waiting::{Waiting, Waits};

/// How much a move has added or completed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// Worlds.
    pub worlds: usize,
    /// Places with names.
    pub anchors: usize,
    /// Links for a kind of portal.
    pub links: usize,
    /// Portals.
    pub portals: usize,
    /// Groups.
    pub groups: usize,
}

impl Taken {
    /// Each number with the text that says it.
    pub fn told(&self) -> impl Iterator<Item = (&'static str, usize)> {
        [
            ("moving.import.worlds", self.worlds),
            ("moving.import.anchors", self.anchors),
            ("moving.import.links", self.links),
            ("moving.import.portals", self.portals),
            ("moving.import.groups", self.groups),
        ]
        .into_iter()
        .filter(|(_, count)| *count > 0)
    }
}
