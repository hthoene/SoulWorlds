//! What commands may use, and what they need the server for.

use std::fmt;
use std::sync::Arc;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::store::Files;
use soulworlds_core::view::View;
use soulworlds_core::work::Operation;

/// What commands may use.
#[derive(Clone)]
pub struct Seen {
    /// The worlds and settings, the same for all of one typed line.
    pub view: Arc<View>,
    /// The files behind them.
    pub files: Arc<dyn Files>,
    /// The worlds in force, and the server.
    pub server: Arc<dyn Server>,
}

/// The worlds in force and the server around them. Nothing here waits for a file or a world.
pub trait Server: Send + Sync {
    /// Changes the worlds at once; the file follows. `edit` gets the newest ones, runs once and must
    /// not ask the server for anything.
    fn change(&self, edit: &mut dyn FnMut(&mut View));

    /// Takes an operation on a world, or says why it cannot be done. It is done beside the tick, and
    /// the asker is told how it has ended.
    fn work(&self, operation: Box<dyn Operation>, asker: Sender) -> Result<(), Message>;

    /// A seed for a new world, for one nobody has chosen.
    fn draw_seed(&self) -> i64;

    /// Everybody in the game, but for those who are hidden from this sender.
    fn people(&self, asker: Sender) -> Vec<Person>;

    /// The topics of the handlers that are awake.
    fn awake(&self) -> Vec<String>;
}

/// A player in the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The name.
    pub name: String,
    /// The world they are in.
    pub world: Key,
}

impl fmt::Debug for Seen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seen")
            .field("view", &self.view)
            .finish_non_exhaustive()
    }
}
