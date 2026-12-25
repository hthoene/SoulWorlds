//! What holds in a world: showing and changing it.

use soulkit::command::kind::Choice;
use soulkit::command::{Call, Failure, Fault, Sender};
use soulkit::message::{Message, Tone};
use soulworlds_core::outside;
use soulworlds_core::store;
use soulworlds_core::view::World;
use soulworlds_core::world::Entry;
use soulworlds_core::world::property::Property;

use crate::{Command, SoulWorlds};

/// Who may change properties, and so also sees hidden worlds.
pub const NODE: &str = "soulworlds.core.modify";
/// Who may see them.
pub const INFO: &str = "soulworlds.core.info";

soulkit::area! { Command: change, info, meta_info, meta_modify }

pub use info::line;

/// What to do with a property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Set,
    Add,
    Remove,
    Reset,
}

pub const ACTIONS: Choice<Action> = Choice(&[
    (&["set"], Action::Set),
    (&["add"], Action::Add),
    (&["remove"], Action::Remove),
    (&["reset"], Action::Reset),
]);

impl Action {
    /// Does it to a property of something.
    pub fn apply<T: Default>(
        self,
        property: &Property<T>,
        to: &mut T,
        value: &str,
    ) -> Result<(), Message> {
        match self {
            Self::Set => property.set(to, value),
            Self::Add => property.add(to, value),
            Self::Remove => property.remove(to, value),
            Self::Reset => {
                property.reset(to);
                Ok(())
            }
        }
    }
}

/// The value an action needs, which stands at the end of the line; empty for `reset`.
pub fn needed(
    call: &Call<'_, SoulWorlds>,
    action: Action,
    value: Option<String>,
) -> Result<String, Failure> {
    match (action, value) {
        (Action::Reset, None) => Ok(String::new()),
        (Action::Reset, Some(value)) => Err(at_value(call, &value, Message::new("common.surplus"))),
        (_, None) => Err(Fault::end(Message::new("common.missing").arg("value")).into()),
        (_, Some(value)) => Ok(value),
    }
}

/// Asks other plugins whether a property or a text may have another value, `None` if it goes.
pub fn ask(
    call: &Call<'_, SoulWorlds>,
    world: &World,
    property: &str,
    value: Option<&str>,
) -> Result<(), Failure> {
    let server = &call.own().server;
    let Some(number) = server.open_question() else {
        return Ok(());
    };
    let player = match call.sender() {
        Sender::Player(id) => Some(id),
        _ => None,
    };
    let lines = outside::ask(number, "property", player, &(&*world.entry).into());
    let lines = lines.with("property", property).with_some("value", value);
    let is_refused = call
        .caller()
        .is_refused(outside::ASK, lines.as_str().as_bytes());
    let why = server.close_question(number);
    if is_refused {
        return Err(why.tone(Tone::Error).into());
    }
    Ok(())
}

/// Changes what is known about a world, whatever has become of it since the line was typed.
pub fn edit<R>(
    call: &Call<'_, SoulWorlds>,
    world: &World,
    edit: impl Fn(&mut Entry) -> Result<R, Message>,
) -> Result<R, Failure> {
    let mut is_closed = false;
    let mut changed = None;
    call.own().server.change(call.sender(), &mut |view| {
        is_closed = view.is_closed;
        if !is_closed {
            changed = view.edit(&world.entry.key, &edit);
        }
    });
    if is_closed {
        return Err(store::closed().message().into());
    }
    let gone = || Message::new("kind.unknown-here").arg(&*world.entry.name);
    Ok(changed.ok_or_else(gone)??)
}

/// Something wrong with the value, which stands at the end of the line.
pub fn at_value(call: &Call<'_, SoulWorlds>, value: &str, what: Message) -> Failure {
    let line = call.line().trim_end();
    let end = line.trim_end_matches(['"', '\'']);
    match end.strip_suffix(value) {
        Some(before) if !value.is_empty() => Fault::new(before.len()..end.len(), what).into(),
        _ => what.tone(Tone::Error).into(),
    }
}
