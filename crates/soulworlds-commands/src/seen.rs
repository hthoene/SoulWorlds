//! What commands may use, and what they need the server for.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use soulkit::command::{Caller, OnlinePlayer, Sender};
use soulkit::message::Message;
use soulworlds_core::carried::changes::{Change, What, Who};
use soulworlds_core::destination::{Place, Read};
use soulworlds_core::group::{Mode, Owner, Shares};
use soulworlds_core::name::Key;
use soulworlds_core::portal::{Portal, Selected};
use soulworlds_core::rest::Holder;
use soulworlds_core::rule::Purge;
use soulworlds_core::rule::border::Border;
use soulworlds_core::rule::game::GameRule;
use soulworlds_core::store::Files;
use soulworlds_core::view::View;
use soulworlds_core::work::Operation;
use soulworlds_core::work::order::Order;

use crate::SoulWorlds;
use crate::foreign::Through;

/// The line somebody has typed. Whoever has typed it hears of it as long as a copy is there.
pub trait Answers: Send + Sync + fmt::Debug {
    /// Answers it, from any thread.
    fn answer(&self, what: Message);
}

/// Who has asked for something, for answers that come later. An RCON client reads them only through its
/// line.
#[derive(Clone, Debug)]
pub struct Asker {
    /// Who it is.
    pub sender: Sender,
    /// What they have typed, if they have.
    pub line: Option<Arc<dyn Answers>>,
}

impl From<Sender> for Asker {
    fn from(sender: Sender) -> Self {
        Self { sender, line: None }
    }
}

impl From<&Self> for Asker {
    fn from(asker: &Self) -> Self {
        asker.clone()
    }
}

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
    /// What players do with portals.
    pub portals: Arc<dyn Portals>,
    /// What players carry, wherever they are.
    pub inventories: Arc<dyn Inventories>,
    /// What is different because a plugin or a page runs the command.
    pub through: Through,
    /// What was typed; `None` for what a plugin or a page runs.
    pub line: Option<Arc<dyn Answers>>,
}

/// Whoever has typed this command, for answers that come later.
pub(crate) fn asker(caller: &dyn Caller<SoulWorlds>) -> Asker {
    Asker {
        sender: caller.sender(),
        line: caller.own().line.clone(),
    }
}

impl Seen {
    /// Changes the worlds, or those of the trial it is part of.
    pub(crate) fn change(&self, by: Sender, edit: &mut dyn FnMut(&mut View)) {
        match &self.through.trial {
            Some(trial) => trial.change(edit),
            None => self.server.change(by, edit),
        }
    }

    /// The same for groups. Touches files, so only beside the tick.
    pub(crate) fn change_groups(
        &self,
        by: Sender,
        edit: &dyn Fn(&mut View) -> Result<(), Message>,
    ) -> Result<BeforeAndAfter, Message> {
        let Some(trial) = &self.through.trial else {
            return self.inventories.change_groups(by, edit);
        };
        let before = trial.view();
        trial.change(edit)?;
        Ok((before, trial.view()))
    }

    /// Takes out what a portal that is gone was filled with.
    pub(crate) fn clear(&self, portal: &Portal) {
        match &self.through.trial {
            Some(trial) => trial.clear(portal),
            None => self.portals.clear(portal),
        }
    }

    /// Takes an operation on a world, or says why it cannot be done.
    pub(crate) fn work(&self, operation: Box<dyn Operation>, asker: Asker) -> Result<(), Message> {
        let order = self.through.order.clone();
        self.server.work(operation, asker, order)
    }
}

/// The worlds in force and the server around them. Nothing here waits for a file or a world.
pub trait Server: Send + Sync {
    /// Changes the worlds at once; the file follows. `edit` gets the newest ones, runs once and must
    /// not ask the server for anything. `by` is who has asked for it.
    fn change(&self, by: Sender, edit: &mut dyn FnMut(&mut View));

    /// The number of a question to other plugins, if one wants to be asked.
    fn open_question(&self) -> Option<u64>;

    /// The question is over. Answers why it was refused, if it was.
    fn close_question(&self, number: u64) -> Message;

    /// Takes an operation on a world, or says why it cannot be done. It is done beside the tick, and
    /// the asker is told how it has ended, unless it is an `order`: then whoever has given it is.
    fn work(
        &self,
        operation: Box<dyn Operation>,
        asker: Asker,
        order: Option<Arc<Order>>,
    ) -> Result<(), Message>;

    /// All rules of the game this server has, by name.
    fn game_rules(&self) -> Arc<[GameRule]>;

    /// What plugins have registered that makes terrain.
    fn generators(&self) -> Vec<Registered>;

    /// When a loaded world was last saved, in seconds since 1970; `None` if not since it was loaded.
    fn last_save(&self, world: &Key) -> Result<Option<u64>, Message>;

    /// The value of a rule in a loaded world.
    fn game_rule(&self, world: &Key, rule: &GameRule) -> Option<String>;

    /// Sets a rule in a loaded world to a value it has [read](GameRule::read).
    fn set_game_rule(&self, world: &Key, rule: &GameRule, value: &str) -> Result<(), Message>;

    /// Looks at the border of a loaded world and perhaps changes it. The asker gets the answer.
    fn border(&self, world: &Key, look: AtBorder, asker: Asker) -> Result<(), Message>;

    /// Removes beings of a loaded world, a few in each tick. The asker is told how many it were.
    fn purge(&self, world: &Key, purge: Purge, asker: Asker) -> Result<(), Message>;

    /// What there is to lose with a world. Reads files for up to two seconds, so only beside the tick.
    fn weigh(&self, world: &Key) -> Weighed;

    /// Finds out what the loaded worlds take, on the owner of each and then beside the tick. The asker
    /// gets the answer.
    fn usage(&self, show: ShowUsage, asker: Asker);

    /// The seconds since 1970.
    fn now(&self) -> u64;

    /// A seed for a new world, for one nobody has chosen.
    fn draw_seed(&self) -> i64;

    /// Everybody in the game, but for those who are hidden from this sender.
    fn people(&self, asker: Sender) -> Vec<Person>;

    /// Takes over what another plugin or server has left in a folder. Reads and writes files, so only
    /// beside the tick. Answers what has come over; the asker is told once the players are done.
    fn take_over(&self, what: Moving, asker: Asker) -> Result<Vec<Message>, Message>;

    /// The topics of the handlers that are awake.
    fn awake(&self) -> Vec<String>;
}

/// A generator of a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registered {
    /// As it is typed: `plugin:<name>`, to which `:<id>` can be added.
    pub name: String,
    /// The plugin.
    pub plugin: String,
}

/// What is taken over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Moving {
    /// Worlds, settings and players of Multiverse.
    Multiverse {
        /// Where its folders lie; `None`: beside ours.
        folder: Option<String>,
        /// Whether it is only told what would happen.
        only_shows: bool,
    },
    /// The files a server keeps for its players.
    PlayerData {
        /// The world that gets them.
        world: Key,
        /// Where they lie; `None`: in the folder of the world.
        folder: Option<String>,
        /// Whether sets that are there give way.
        replaces: bool,
    },
}

/// What there is to lose with a world.
#[derive(Clone, Copy, Debug, Default)]
pub struct Weighed {
    /// The bytes of its files.
    pub bytes: Counted,
    /// Those who have their last position or their bed there.
    pub players: Counted,
}

/// A number that was counted as long as there was time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counted {
    /// How many there are, or at least.
    pub number: u64,
    /// Whether these are all.
    pub is_all: bool,
}

/// What the loaded worlds take.
#[derive(Clone, Debug, Default)]
pub struct Usage {
    /// Each of them, in any order.
    pub worlds: Vec<Use>,
    /// The longest time SoulWorlds has held up a tick since the start, and the text that says what
    /// for.
    pub longest: Option<(Duration, &'static str)>,
}

/// What a loaded world takes.
#[derive(Clone, Debug)]
pub struct Use {
    /// The world.
    pub world: Key,
    /// The players in it.
    pub players: u32,
    /// Its loaded chunks.
    pub chunks: u32,
    /// The beings in it, players among them.
    pub beings: u32,
    /// The bytes of its files.
    pub bytes: Counted,
    /// How long its ticks take on average, in ms.
    pub tick: f64,
    /// What keeps it loaded besides its players.
    pub holders: Vec<Holder>,
}

/// Says in words what the loaded worlds take.
pub type ShowUsage = Box<dyn FnOnce(Usage) -> Vec<Message> + Send>;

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
    fn go(&self, trip: Trip, asker: Asker);

    /// Tells a player whether they could go somewhere, and if not, why.
    fn check(&self, player: u128, to: Read);

    /// Makes a place the spawn of its world.
    fn set_spawn(&self, place: Place, asker: Asker);
}

/// What players do with portals, as long as they are in the game.
pub trait Portals: Send + Sync {
    /// The box a player has selected, or why there is none.
    fn selected(&self, player: u128) -> Result<Selected, Message>;

    /// Gives a player the tool for that, and answers how it works.
    fn give_wand(&self, player: u128) -> Result<Message, Message>;

    /// The name of the portal a player has chosen, which may be gone by now.
    fn chosen(&self, player: u128) -> Option<String>;

    /// Chooses one, and shows where it is if a plugin for selections is there.
    fn choose(&self, player: u128, portal: &Portal);

    /// Whether portals only tell this player what they are; changes that, without a wish to what it
    /// is not.
    fn debug(&self, player: u128, wanted: Option<bool>) -> bool;

    /// Takes out what a portal that is gone was filled with, if its world is loaded.
    fn clear(&self, portal: &Portal);
}

/// The worlds before a change of groups, and after it.
pub type BeforeAndAfter = (Arc<View>, Arc<View>);

/// What players carry in each world and group, also of those who are away.
pub trait Inventories: Send + Sync {
    /// Opens a menu of a set for a player. It comes a moment later, or they are told why not.
    fn show(&self, viewer: u128, show: Show);

    /// Puts new items into a set. The asker is told how it went. Fails if there is no such item.
    fn give(&self, gift: Gift, asker: Asker) -> Result<(), Message>;

    /// Changes sets of many players. When this returns, the change is noted and will be done, whatever
    /// happens; the asker is told how far it is. Touches files, so only beside the tick.
    fn change_all(&self, who: Who, edit: Edit, asker: Asker) -> Result<(), Message>;

    /// The newest change that can be taken back. Only beside the tick.
    fn last_change(&self) -> Option<Arc<Change>>;

    /// How many players the server knows. Reads a folder, so only beside the tick.
    fn count(&self) -> usize;

    /// Changes groups, and gives worlds that have something for themselves from now on a copy of what
    /// players had in the group. `edit` may run several times. Touches files, so only beside the tick.
    fn change_groups(
        &self,
        by: Sender,
        edit: &dyn Fn(&mut View) -> Result<(), Message>,
    ) -> Result<BeforeAndAfter, Message>;
}

/// Which set somebody wants to see.
#[derive(Clone, Debug)]
pub struct Show {
    /// Whose it is.
    pub player: u128,
    /// The name of that player.
    pub name: Message,
    /// The world or group, by name.
    pub place: String,
    /// Which sets belong there.
    pub of: Vec<(Owner, Shares)>,
    /// The game mode; `None` for the one that would be worn.
    pub mode: Option<Mode>,
    /// Whether it is the ender chest and not the inventory.
    pub is_ender_chest: bool,
    /// Whether items can be taken out and put in.
    pub can_change: bool,
}

/// New items for a player.
#[derive(Clone, Debug)]
pub struct Gift {
    /// Who gets them.
    pub player: u128,
    /// The name of that player.
    pub name: Message,
    /// The world or group, by name.
    pub place: String,
    /// Whose inventory it is there.
    pub owner: Owner,
    /// The game mode; `None` for the one that would be worn.
    pub mode: Option<Mode>,
    /// The item, by its id or as SNBT.
    pub item: String,
    /// How many of it.
    pub amount: u32,
}

/// What shall become of sets.
#[derive(Clone, Debug)]
pub enum Edit {
    /// The change as it is.
    Change(What),
    /// They get what this player has now.
    Copy {
        /// Whose sets are copied.
        from: u128,
        /// Of which worlds and groups; `None` for all.
        of: Option<Vec<Owner>>,
        /// In which game modes; none for all.
        modes: Vec<Mode>,
    },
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
