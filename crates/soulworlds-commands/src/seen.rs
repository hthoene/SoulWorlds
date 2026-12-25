//! What commands may use, and what they need the server for.

use std::fmt;
use std::sync::Arc;

use soulkit::command::{OnlinePlayer, Sender};
use soulkit::message::Message;
use soulworlds_core::destination::{Place, Read};
use soulworlds_core::name::Key;
use soulworlds_core::rule::Purge;
use soulworlds_core::rule::border::Border;
use soulworlds_core::rule::game::GameRule;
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
    /// Taking players somewhere.
    pub travel: Arc<dyn Travel>,
}

/// The worlds in force and the server around them. Nothing here waits for a file or a world.
pub trait Server: Send + Sync {
    /// Changes the worlds at once; the file follows. `edit` gets the newest ones, runs once and must
    /// not ask the server for anything. `by` is who has asked for it.
    fn change(&self, by: Sender, edit: &mut dyn FnMut(&mut View));

    /// Takes an operation on a world, or says why it cannot be done. It is done beside the tick, and
    /// the asker is told how it has ended.
    fn work(&self, operation: Box<dyn Operation>, asker: Sender) -> Result<(), Message>;

    /// All rules of the game this server has, by name.
    fn game_rules(&self) -> Arc<[GameRule]>;

    /// The value of a rule in a loaded world.
    fn game_rule(&self, world: &Key, rule: &GameRule) -> Option<String>;

    /// Sets a rule in a loaded world to a value it has [read](GameRule::read).
    fn set_game_rule(&self, world: &Key, rule: &GameRule, value: &str) -> Result<(), Message>;

    /// Looks at the border of a loaded world and perhaps changes it. The asker gets the answer.
    fn border(&self, world: &Key, look: AtBorder, asker: Sender) -> Result<(), Message>;

    /// Removes beings of a loaded world, a few in each tick. The asker is told how many it were.
    fn purge(&self, world: &Key, purge: Purge, asker: Sender) -> Result<(), Message>;

    /// A seed for a new world, for one nobody has chosen.
    fn draw_seed(&self) -> i64;

    /// Everybody in the game, but for those who are hidden from this sender.
    fn people(&self, asker: Sender) -> Vec<Person>;

    /// The topics of the handlers that are awake.
    fn awake(&self) -> Vec<String>;
}

/// Gets a border as it is and says how it shall be, or `None` to leave it, and what the asker is
/// told once it is so.
pub type AtBorder =
    Box<dyn FnOnce(Border) -> Result<(Option<Border>, Vec<Message>), Message> + Send>;

/// Taking players somewhere. Nothing here waits for a world or a chunk: whoever is concerned is told
/// later how it ended.
pub trait Travel: Send + Sync {
    /// Where a player is; `None` if they are not in the game, or have only just joined.
    fn here(&self, player: u128) -> Option<Place>;

    /// Takes players somewhere. The rights of the asker for the destination have been looked at,
    /// but not whether they and the players may go to its world.
    fn go(&self, trip: Trip, asker: Sender);

    /// Tells a player whether they could go somewhere, and if not, why.
    fn check(&self, player: u128, to: Read);

    /// Makes a place the spawn of its world.
    fn set_spawn(&self, place: Place, asker: Sender);
}

/// Who shall go where.
#[derive(Clone, Debug)]
pub struct Trip {
    /// The players, each with a destination.
    pub who: Vec<(OnlinePlayer, Read)>,
    /// Whether they go there also if it is not safe.
    pub is_unsafe: bool,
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
