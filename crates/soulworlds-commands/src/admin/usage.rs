//! `/worlds usage`: which world makes the server work, and how much it takes.

use soulkit::arguments;
use soulkit::command::kind::PAGE;
use soulkit::command::page::page_turned;
use soulkit::command::{LongSetting, Outcome, Sender};
use soulkit::message::{Message, Tone};
use soulworlds_core::rest::Holder;
use soulworlds_core::work::size;

use crate::seen::asker;
use crate::modify::INFO;
use crate::seen::{Usage, Use};
use crate::{Command, SoulWorlds, WORLDS, look};

arguments! {
    struct Input for SoulWorlds {
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
    }
}

pub const COMMAND: Command = Command::new(&["usage"], INFO, |given, call| {
    let page = Input::read(given)?.page;
    let seen = call.own();
    let hidden = seen.view.worlds().iter().filter(|world| !look::is_shown(world, call.caller()));
    let hidden: Vec<_> = hidden.map(|world| world.entry.key.clone()).collect();
    let (view, is_whole) = (seen.view.clone(), call.sender() == Sender::Console && page.is_none());
    let show = move |usage: Usage| {
        let Usage { mut worlds, longest } = usage;
        worlds.retain(|one| !hidden.contains(&one.world));
        // What takes the same time goes by what costs some with every tick.
        let work = |one: &Use| one.beings.saturating_add(one.chunks);
        worlds.sort_by(|one, other| {
            let tick = tenths(other).cmp(&tenths(one));
            tick.then_with(|| work(other).cmp(&work(one))).then_with(|| one.world.cmp(&other.world))
        });
        let title = Message::new("admin.usage.title");
        let shown = |one: &Use| line(&look::name(&view, &one.world), one);
        let mut lines = if is_whole {
            let lines = worlds.iter().map(shown);
            std::iter::once(title.heading()).chain(lines).collect()
        } else {
            let turn = |to| format!("/worlds usage --page {to}");
            let turned = page_turned(title, &worlds, page, turn, shown);
            turned.unwrap_or_else(|fault| vec![fault.what.tone(Tone::Error)])
        };
        if let Some((time, what)) = longest {
            let time = Message::decimal(time.as_secs_f64() * 1000.0, 1);
            let what = Message::new(what);
            let line = Message::new("admin.usage.longest").arg(time).arg(what);
            lines.push(line.tone(Tone::Quiet));
        }
        lines
    };
    seen.server.usage(Box::new(show), asker(call.caller()));
    Ok(Outcome::Reply(Vec::new()))
})
.within(&WORLDS)
.text("admin.usage")
.takes(Input::PARAMS);

fn line(name: &str, one: &Use) -> Message {
    let bytes = size(one.bytes.number);
    let bytes = if one.bytes.is_all {
        bytes
    } else {
        Message::new("admin.usage.at-least").arg(bytes)
    };
    let line = Message::new("admin.usage.world")
        .arg(name)
        .arg(Message::decimal(one.tick, 1))
        .arg(one.players)
        .arg(one.chunks)
        .arg(one.beings)
        .arg(bytes);
    if one.holders.is_empty() {
        return line;
    }
    let holders = Message::listed(one.holders.iter().map(Holder::message));
    Message::dotted([line, Message::new("admin.usage.held").arg(holders)])
}

/// The time of its ticks as it is shown.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a tick is neither negative nor that long"
)]
fn tenths(one: &Use) -> u64 {
    (one.tick * 10.0).round() as u64
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn the_world_that_makes_the_most_work_comes_first() {
        let town = Town::new("usage", &["arena", "lobby", "secret"]);
        for (name, number) in [("arena", 1), ("lobby", 2), ("secret", 3)] {
            town.open(name, number);
        }
        town.edit("secret", |entry| entry.properties.look.hidden = true);
        let typed = |line: &str, who: &Somebody<_>| {
            let answer = type_line(COMMANDS, line, who, &english()).lines;
            (answer, town.told())
        };
        let anna = Somebody::player(town.seen()).without("soulworlds.core.modify");
        let (answer, told) = typed("/worlds usage", &anna);
        assert!(answer.is_empty(), "{answer:?}");
        assert_eq!(
            told,
            [
                "Loaded worlds",
                "lobby: 1.3 ms a tick, 2 players, 200 chunks, 20 beings, 12 MB",
                "arena: 1.3 ms a tick, 1 players, 100 chunks, 10 beings, at least 12 MB · \
                 kept loaded by the plugin shop (3 chunks)",
                "The longest SoulWorlds has held up a tick since the start: 1.3 ms, for removing beings.",
            ]
        );
        assert_eq!(typed("/worlds usage -p 2", &anna).1[0], "The last page is 1.");
        assert_eq!(typed("/worlds usage", &Somebody::console(town.seen())).1.len(), 5);
    }
}
