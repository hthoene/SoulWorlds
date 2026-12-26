//! Runs one line in the name of somebody.

use std::fmt;
use std::sync::Arc;

use soulkit::command::caller::{About, OnlinePlayer, Sender, View, WorldName};
use soulkit::command::players::{KnownPlayer, NoPlayer};
use soulkit::command::run::{go_on, run_in};
use soulkit::command::spec::all;
use soulkit::command::{Caller, Outcome};
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit::pos::BlockPos;
use soulworlds_core::portal::Selected;
use soulworlds_core::work::order::Order;

use super::{Line, Trial};
use crate::{Seen, SoulWorlds, WORLDS, in_use};

/// An answered question can lead to another one, but not to many.
const MOST_ASKED: usize = 4;

/// Whether a player in the game has a permission.
pub type May<'a> = &'a dyn Fn(u128, &str) -> bool;

/// Somebody for whom a line runs. For one line: the next one has to see what this one has changed.
pub struct Behalf<'a> {
    caller: &'a dyn Caller<SoulWorlds>,
    may: May<'a>,
    /// `None`: the console, or a plugin for itself, which may everything.
    player: Option<u128>,
    plugin: &'a str,
    own: Seen,
}

/// Why a line has done nothing.
#[derive(Debug)]
pub enum Stopped {
    /// Somebody has to agree to this first.
    Ask(Message),
    /// They lack a permission.
    NotAllowed(Message),
    /// It cannot be done.
    Refused(Message),
}

impl fmt::Debug for Behalf<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Behalf")
            .field("player", &self.player)
            .finish_non_exhaustive()
    }
}

impl<'a> Behalf<'a> {
    /// This player, or the console, through `plugin`. `caller` is the server around them.
    pub fn new(
        caller: &'a dyn Caller<SoulWorlds>,
        may: May<'a>,
        plugin: &'a str,
        player: Option<u128>,
    ) -> Self {
        Self {
            caller,
            may,
            player,
            plugin,
            own: caller.own().clone(),
        }
    }

    /// Work that begins belongs to this order.
    #[must_use]
    pub fn ordering(mut self, order: Arc<Order>) -> Self {
        self.own.through.order = Some(order);
        self
    }

    /// Changes only this copy, which it sees as it is by now.
    #[must_use]
    pub fn trying(mut self, trial: &Arc<Trial>) -> Self {
        self.own.view = trial.view();
        self.own.through.trial = Some(Arc::clone(trial));
        self
    }

    /// This box counts as selected.
    #[must_use]
    pub fn at(mut self, area: Option<Selected>) -> Self {
        self.own.through.area = area;
        self
    }

    /// Runs a line and answers what it says. `is_agreed`: they have agreed to what it would ask them.
    /// Waits for whatever it waits for, so only beside the tick unless the line is known to be quick.
    pub fn run(&self, line: &Line, is_agreed: bool) -> Result<Vec<Message>, Stopped> {
        let commands = in_use();
        // Otherwise there would be no such command for them.
        let command = all(commands).find(|command| command.names.contains(&line.name));
        if let Some(command) = command.filter(|command| !self.may(command.permission)) {
            let what = Message::new("admin.through.not-allowed").arg(command.permission);
            return Err(Stopped::NotAllowed(what));
        }
        let typed = format!("{} {}", line.name, line.behind);
        let mut outcome = run_in(commands, &WORLDS, typed.trim(), self);
        let mut asked = 0;
        loop {
            outcome = match outcome {
                Outcome::Reply(lines) => {
                    let first = lines.first();
                    return match first.filter(|line| line.tone == Tone::Error) {
                        Some(wrong) => Err(Stopped::Refused(wrong.clone())),
                        None => Ok(lines),
                    };
                }
                Outcome::Later(job) => go_on(job, self),
                Outcome::Own(never) => match never {},
                Outcome::Ask(question) => {
                    if !is_agreed || asked == MOST_ASKED {
                        return Err(Stopped::Ask(question.question().why().clone()));
                    }
                    asked += 1;
                    question.agreed(self)
                }
                // Nothing here answers a question that is open for somebody else.
                _ => return Ok(Vec::new()),
            }
        }
    }
}

impl Caller<SoulWorlds> for Behalf<'_> {
    fn sender(&self) -> Sender {
        self.player.map_or(Sender::Console, Sender::Player)
    }

    fn may(&self, node: &str) -> bool {
        self.player.is_none_or(|player| (self.may)(player, node))
    }

    fn position(&self) -> Option<BlockPos> {
        None
    }

    fn view(&self) -> Option<View> {
        None
    }

    fn world(&self) -> Option<String> {
        None
    }

    fn worlds(&self) -> Vec<WorldName> {
        self.caller.worlds()
    }

    fn players(&self) -> Vec<OnlinePlayer> {
        self.caller.players()
    }

    fn player(&self, name: &str) -> Option<OnlinePlayer> {
        self.caller.player(name)
    }

    fn find_player(&self, name: &str) -> Result<KnownPlayer, NoPlayer> {
        self.caller.find_player(name)
    }

    fn player_name(&self, id: u128) -> Option<String> {
        self.caller.player_name(id)
    }

    fn own(&self) -> &Seen {
        &self.own
    }

    fn about(&self) -> About {
        self.caller.about()
    }

    fn reload_texts(&self) -> Vec<Problem> {
        Vec::new()
    }

    /// Others are told who calls, too.
    fn is_refused(&self, event: &str, data: &[u8]) -> bool {
        let line = format!("by={}\n", self.plugin);
        self.caller
            .is_refused(event, &[data, line.as_bytes()].concat())
    }
}
