//! Copying, making anew and deleting worlds, and bringing back what is kept of them.

use std::hash::Hash;

use soulkit::command::run::Answer;
use soulkit::command::{Call, Caller, Outcome, Sender};
use soulkit::message::Message;
use soulworlds_core::kept::Kept;
use soulworlds_core::view::World;
use soulworlds_core::work::{Operation, check, size};

use crate::{Command, Counted, SoulWorlds, question};

mod kinds;

soulkit::area! { Command: clone, regen, delete, deleted, restore, purge_deleted }

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// Something that takes a world away, so somebody has to agree first.
struct Sure<O> {
    operation: O,
    /// The world that goes.
    world: World,
    /// What is asked. What there is to lose follows behind it.
    why: Message,
    /// What is said once it has begun.
    begun: Message,
    /// Whether players in the world are sent away.
    sends_away: bool,
}

impl<O: Operation + 'static> Sure<O> {
    /// Asks, and hands the operation over. `how` is what was typed besides the world.
    fn ask(
        self,
        call: &Call<'_, SoulWorlds>,
        how: impl Hash + Send + 'static,
    ) -> Answer<SoulWorlds> {
        let entry = &self.world.entry;
        check(&self.operation, &call.own().view)?;
        let everybody = call.own().server.people(Sender::Console).into_iter();
        let people = everybody.filter(|person| person.world == entry.key);
        let mut people: Vec<_> = people.map(|person| person.name).collect();
        people.sort_unstable();
        if !people.is_empty() && !self.sends_away {
            let names = Message::listed(people.into_iter().map(Message::text));
            let refused = Message::new("work.unload.people").arg(&*entry.name);
            return Err(refused.arg(names).into());
        }
        // Somebody who comes or goes meanwhile changes what was asked.
        let stamp = (entry.name.clone(), self.world.is_open(), people, how);
        let (agreement, sender) = (call.agreement(), call.sender());
        // How much there is to lose is looked up beside the tick.
        Ok(Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
            let (server, view) = (&caller.own().server, &caller.own().view);
            let there = server.weigh(&self.world.entry.key);
            let holds = Message::new("kept.holds")
                .arg(counted(&there.bytes, size))
                .arg(counted(&there.players, |players| {
                    Message::text(players.to_string())
                }));
            let why = Message::join([self.why, Message::text(" "), holds]);
            agreement.confirm(question(&view.settings, why, stamp))?;
            server.work(Box::new(self.operation), sender)?;
            Ok(self.begun.into())
        }))
    }
}

/// A number, or that it is at least so much.
fn counted(count: &Counted, shown: impl Fn(u64) -> Message) -> Message {
    let number = shown(count.number);
    if count.is_all {
        number
    } else {
        Message::new("kept.at-least").arg(number)
    }
}

/// How long something is, in the largest unit that says enough.
fn span(seconds: u64) -> Message {
    if seconds < MINUTE {
        return Message::new("kept.time.moment");
    }
    let (key, unit) = if seconds < HOUR {
        ("kept.time.minutes", MINUTE)
    } else if seconds < 2 * DAY {
        ("kept.time.hours", HOUR)
    } else {
        ("kept.time.days", DAY)
    };
    Message::new(key).arg(seconds / unit)
}

/// A question that says how long the world is kept, or the other one if it is not.
fn lasting(call: &Call<'_, SoulWorlds>, kept: &'static str, gone: &'static str) -> Message {
    match call.own().view.settings.deleted_worlds.keep_for {
        0 => Message::new(gone),
        hours => Message::new(kept).arg(hours),
    }
}

/// The command that brings a kept world back.
fn restoring(kept: &Kept) -> String {
    format!("/worlds restore #{}", kept.number)
}
