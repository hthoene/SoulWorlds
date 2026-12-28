//! Groups of worlds that share what players carry, and the sets of players from outside.

use soulkit::command::confirm::Agreement;
use soulkit::command::run::Answer;
use soulkit::command::{Call, Caller, Failure, Outcome, Sender};
use soulkit::message::{Message, Tone};
use soulworlds_core::carried::changes::Who;
use soulworlds_core::group::{self, Group, Groups, Mode, Owner, Share, Shares};
use soulworlds_core::name::Key;
use soulworlds_core::named::Named as _;
use soulworlds_core::view::{View, World};
use soulworlds_core::world::Identity;

use crate::seen::{Asker, asker};
use crate::{Command, Edit, SoulWorlds, look, question};

mod kinds;
#[cfg(test)]
mod tests;

soulkit::area! {
    Command: add_disabled_shares, add_shares, add_worlds, bulk_clear, bulk_clone_group, bulk_clone_player,
    bulk_delete, bulk_undo, check, config, create_group, delete_group, give, info, list, modify,
    reload, remove_disabled_shares, remove_shares, remove_worlds, toggle, view
}

/// Changes groups beside the tick. What worlds take along when they leave one is noted before.
fn change_groups(
    sender: Sender,
    edit: impl Fn(&mut Groups) -> Result<(), Message> + Send + 'static,
    answer: impl FnOnce(&View, &View) -> Vec<Message> + Send + 'static,
) -> Outcome<SoulWorlds> {
    Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
        let (before, after) = caller.own().change_groups(sender, &|view| {
            if view.groups().is_closed {
                return Err(Message::new("inventory.closed"));
            }
            let before = found(view);
            view.change_groups(&edit)?;
            let is_new = |one: &group::Conflict| {
                let mut before = before.iter();
                !before.any(|old| {
                    let is_pair = old.first == one.first && old.second == one.second;
                    is_pair && old.world == one.world && (one.shares - old.shares).is_empty()
                })
            };
            let new = found(view).into_iter().find(is_new);
            new.map_or(Ok(()), |one| Err(told(&one)))
        })?;
        Ok(answer(&before, &after).into())
    })
}

/// Changes one group that is there, and says what it shares then.
fn change_group(
    call: &Call<'_, SoulWorlds>,
    name: String,
    edit: impl Fn(&mut Group) + Send + 'static,
) -> Outcome<SoulWorlds> {
    let shown = name.clone();
    change_groups(
        call.sender(),
        move |groups| {
            let group = groups.find(&name).cloned();
            let mut group = group.ok_or_else(|| Message::new("inventory.no-group").arg(&*name))?;
            edit(&mut group);
            groups.set(group);
            Ok(())
        },
        move |_, after| {
            after
                .groups()
                .find(&shown)
                .map(shares_what)
                .into_iter()
                .collect()
        },
    )
}

fn found(view: &View) -> Vec<group::Conflict> {
    let all = view.worlds().iter();
    let all = all.map(|world| (&*world.entry.name, &world.entry.key));
    group::conflicts(view.groups(), all)
}

/// A conflict as a refusal.
fn told(one: &group::Conflict) -> Message {
    Message::new("inventory.would-conflict")
        .arg(&*one.first)
        .arg(&*one.second)
        .arg(&*one.world)
        .arg(one.shares.names().join(", "))
        .tone(Tone::Error)
}

/// Which worlds share what now.
fn shares_what(group: &Group) -> Message {
    let line = Message::new("inventory.shares-what").arg(shown(group));
    let line = line.arg(worlds_of(group)).arg(shares(group.shares));
    if group.disabled.is_empty() {
        return line;
    }
    let more = Message::new("inventory.leaves-alone").arg(shares(group.disabled));
    Message::join([line, Message::text(" "), more])
}

/// Its name, which can be clicked to see more of it.
fn shown(group: &Group) -> Message {
    let info = format!("/worlds inventories info {}", group.name());
    let click = soulkit::message::Click::Suggest(info);
    Message::text(group.name()).tone(Tone::Accent).click(click)
}

fn worlds_of(group: &Group) -> Message {
    let names = group.worlds.iter().map(|worlds| worlds.text().to_owned());
    listed(&names.collect::<Vec<_>>())
}

fn shares(shares: Shares) -> Message {
    listed(&shares.names())
}

fn listed(names: &[String]) -> Message {
    if names.is_empty() {
        Message::new("inventory.nothing").tone(Tone::Quiet)
    } else {
        Message::text(names.join(", ")).tone(Tone::Value)
    }
}

/// Says of a world that is about to be made that players have an inventory of its own there, and how to
/// change that.
pub fn of_its_own(view: &View, name: &str, key: &Key) -> Option<Message> {
    // The identity plays no part in whether it is one of its own.
    let wants = view.wants_of(name, key, Some(Identity(0)));
    let mut parts = wants.parts().iter();
    if !parts.any(|(owner, own)| is_worlds(*owner) && own.has(Share::InventoryContents)) {
        return None;
    }
    let groups = view.groups();
    let group = groups.find(group::DEFAULT);
    let group = group.or_else(|| groups.all().first().map(|group| &**group));
    let line = Message::new("inventory.of-its-own").arg(name);
    let Some(group) = group else {
        return Some(line);
    };
    let typed = format!(
        "/worlds inventories add-worlds {} {}",
        group.name(),
        key.short()
    );
    let more = Message::new("inventory.of-its-own.join").arg(Message::typed(typed));
    Some(Message::join([line, Message::text(" "), more]))
}

/// How what players carry in a world that is made anew can be emptied, if it has something for itself.
pub fn stays(view: &View, world: &World) -> Option<Message> {
    let entry = &world.entry;
    let wants = view.wants_of(&entry.name, &entry.key, entry.identity);
    let has_own = wants.parts().iter().any(|(owner, _)| is_worlds(*owner));
    let name = look::typed_name(view, world);
    let typed = format!("/worlds inventories bulkedit playerprofile clear @all world={name}");
    has_own.then(|| Message::new("inventory.stays").arg(Message::typed(typed)))
}

const fn is_worlds(owner: Owner) -> bool {
    matches!(owner, Owner::World(_))
}

/// Game modes can only be meant if each has sets of its own.
fn check_modes(call: &Call<'_, SoulWorlds>, modes: &[Mode]) -> Result<(), Message> {
    let set = &call.own().view.settings.inventories.share_handling;
    if modes.is_empty() || set.enable_gamemode_share_handling {
        return Ok(());
    }
    Err(Message::new("inventory.modes-off"))
}

/// Without the groups nobody knows whose sets are meant.
fn check_open(call: &Call<'_, SoulWorlds>) -> Result<(), Message> {
    if call.own().view.groups().is_closed {
        return Err(Message::new("inventory.closed"));
    }
    Ok(())
}

/// Asks, and has it done for everybody meant. `what` is what is asked, for so many players.
fn for_many(
    call: &Call<'_, SoulWorlds>,
    who: kinds::Many,
    what: impl FnOnce(Message) -> Message + Send + 'static,
    edit: Edit,
) -> Answer<SoulWorlds> {
    check_open(call)?;
    let by = (call.agreement(), asker(call.caller()));
    Ok(Outcome::later(move |caller: &dyn Caller<SoulWorlds>| {
        ask_and_do(caller, by, who, what, edit)
    }))
}

/// The same beside the tick.
fn ask_and_do(
    caller: &dyn Caller<SoulWorlds>,
    (agreement, asker): (Agreement, Asker),
    who: kinds::Many,
    what: impl FnOnce(Message) -> Message,
    edit: Edit,
) -> Answer<SoulWorlds> {
    let (who, players) = who.find(caller)?;
    let own = caller.own();
    let shown = match &who {
        Who::All => Message::new("inventory.bulk.everybody").arg(own.inventories.count()),
        Who::These(_) => players,
    };
    // How many players there are may change while somebody types.
    let stamp = format!("{who:?}{edit:?}");
    agreement.confirm(question(&own.view.settings, what(shown), stamp))?;
    own.inventories.change_all(who, edit, asker)?;
    Ok(Message::new("inventory.bulk.begun").into())
}

/// Something nobody can do with nobody.
fn nothing_meant() -> Failure {
    Message::new("inventory.bulk.nothing").into()
}
