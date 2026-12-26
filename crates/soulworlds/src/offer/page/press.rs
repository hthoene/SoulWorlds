//! What buttons do: lines of `/worlds` by the person who has pressed them. Work on a world goes on
//! after that under the number of the request, and its end is known after a crash as well.

use std::sync::Arc;

use soulkit_api::panel::{End, Press, Pressed, Progress};
use soulkit_api::{Reason, Refused, Wrong};
use soulkit_server::panel::{Asker, Did, No};
use soulkit_server::sdk::calls::Data;
use soulworlds_api::{self as api, Deed, Reset};
use soulworlds_commands::foreign::{Behalf, Line, Stopped};
use soulworlds_core::work::order::{How, Order};

use super::object::typed;
use super::{Ground, person};
use crate::offer::working;
use crate::orders::Standing;

/// The number of a request as an order has it, which is one of 128 bits. The same for ever, since the
/// file has it.
fn number(id: &str) -> u128 {
    // FNV-1a.
    let step = |sum: u128, letter: u8| {
        (sum ^ u128::from(letter)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)
    };
    let start = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    id.bytes().fold(start, step)
}

/// A text that was typed for a button; `None` if there is none.
pub fn text(press: &Press, field: &str) -> Option<String> {
    let text = press.values.get(field).map(typed);
    text.map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

pub fn is_on(press: &Press, field: &str) -> bool {
    press.values.get(field) == Some(&Data::Bool(true))
}

/// What a copy or new ground shall not take over.
pub fn resets(press: &Press, field: &str) -> Vec<Reset> {
    let Some(Data::List(all)) = press.values.get(field) else {
        return Vec::new();
    };
    all.iter().map(|one| Reset::from(&*typed(one))).collect()
}

fn invalid(wrong: &Wrong) -> Refused {
    Refused::new(Reason::Invalid, wrong.to_string())
}

fn refused<G: Ground>(ground: &G, why: &Stopped) -> No {
    let (reason, why) = match why {
        Stopped::Ask(what) => return No::Ask(ground.say(what)),
        Stopped::NotAllowed(why) => (Reason::NotAllowed, why),
        Stopped::Refused(why) => (Reason::Invalid, why),
    };
    Refused::new(reason, ground.say(why)).into()
}

/// Runs a line that is over at once, and answers what it says.
pub fn say<G: Ground>(ground: &G, press: &Press, who: &Asker, line: &Line) -> Result<Did, No> {
    let person = person(ground, who)?;
    let said = ground.with(|caller| {
        let may = |player, node: &str| ground.may(player, node);
        Behalf::new(caller, &may, &who.plugin, person).run(line, press.asked)
    });
    let said = said.map_err(|why| refused(ground, &why))?;
    let lines: Vec<_> = said.iter().map(|line| ground.say(line)).collect();
    Ok(Pressed::text(lines.join("\n")).into())
}

/// Begins work on a world.
pub fn work<G: Ground>(
    ground: &G,
    press: &Press,
    who: &Asker,
    work: &api::Work,
) -> Result<Did, No> {
    let person = person(ground, who)?;
    let (line, world) = working::line(work).map_err(|wrong| invalid(&wrong))?;
    if line.behind.contains(char::is_control) {
        return Err(Refused::new(Reason::Invalid, "it has to be one line").into());
    }
    let order = Arc::new(Order {
        id: number(&press.id),
        plugin: who.plugin.as_str().into(),
        work: work.work.word().into(),
        world: world.into(),
    });
    let orders = ground.orders();
    if !matches!(
        orders.take(&order, ground.most_orders())?,
        Standing::Unknown
    ) {
        return Ok(Did::Begun);
    }
    let done = ground.with(|caller| {
        let may = |player, node: &str| ground.may(player, node);
        let own = Behalf::new(caller, &may, &who.plugin, person);
        own.ordering(Arc::clone(&order)).run(&line, press.asked)
    });
    if let Err(why) = done {
        orders.forget(&order);
        return Err(refused(ground, &why));
    }
    Ok(Did::Begun)
}

/// How far the work of a request is; `None` if it has never begun any, or that is long ago. None of
/// it can be stopped: a world is loaded, unloaded or deleted as a whole.
pub fn far<G: Ground>(ground: &G, plugin: &str, id: &str) -> Option<Progress> {
    let goes_on = |text: &str| Some(Progress::going_on().text(text).can_stop(false));
    let ended = match ground.orders().standing(plugin, number(id)) {
        Standing::Unknown => return None,
        // Whoever asks right after a crash would take the work for lost.
        Standing::Unread => return goes_on("SoulWorlds is starting"),
        Standing::Waiting => return goes_on("waits until it is its turn"),
        Standing::Running => return goes_on("is at work on the world"),
        Standing::Ended(ended) => ended,
    };
    if ended.how == How::Done {
        let what = match Deed::from(&*ended.order.work) {
            Deed::Create => "is made",
            Deed::Load => "is loaded",
            Deed::Unload => "is unloaded",
            Deed::Remove => "is removed from the list; its folder is still there",
            Deed::Clone => "is copied",
            Deed::Regenerate => "is made anew",
            Deed::Delete => "is deleted",
            Deed::Restore => "is back",
            Deed::Purge => "is deleted for good",
            _ => "is done",
        };
        let text = format!("{} {what}.", ended.order.world);
        return Some(Progress::over(End::Done, None).text(text));
    }
    let why = ended.why.as_deref().unwrap_or("it did not work");
    Some(Progress::over(End::Failed, None).text(why.to_owned()))
}
