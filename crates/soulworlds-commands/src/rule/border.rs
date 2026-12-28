//! What the commands for the border have in common.

use soulkit::command::run::Answer;
use soulkit::command::{Call, Outcome};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::rule::border::{Border, Change};

use crate::SoulWorlds;
use crate::kind::open_world_of;
use crate::seen::asker;

/// Who may change a border and look at it.
pub const NODE: &str = "soulworlds.core.worldborder";

/// Changes the border of a world and says with `say` how it is now, given the name of the world.
pub fn change(
    call: &Call<'_, SoulWorlds>,
    world: Option<Key>,
    change: Change,
    say: impl FnOnce(&Border, &str) -> Message + Send + 'static,
) -> Answer<SoulWorlds> {
    look(call, world, move |border, name| {
        let border = border.with(change)?;
        let now = say(&border, name);
        Ok((Some(border), vec![now]))
    })
}

/// Looks at the border of a world. The answer comes from there.
pub fn look(
    call: &Call<'_, SoulWorlds>,
    world: Option<Key>,
    look: impl FnOnce(Border, &str) -> Result<(Option<Border>, Vec<Message>), Message> + Send + 'static,
) -> Answer<SoulWorlds> {
    let entry = open_world_of(call, world)?.entry;
    let key = entry.key.clone();
    let look = Box::new(move |border| look(border, &entry.name));
    call.own().server.border(&key, look, asker(call.caller()))?;
    Ok(Outcome::Reply(Vec::new()))
}

/// How wide it is now or will be.
pub fn width(border: &Border, name: &str) -> Message {
    let line = if border.ticks > 0 {
        Message::new("rule.border.grows")
    } else {
        Message::new("rule.border.width")
    };
    let line = line.arg(name).arg(number(border.target));
    if border.ticks > 0 {
        line.arg(number(seconds(border.ticks)))
    } else {
        line
    }
}

/// Ticks as seconds.
pub fn seconds(ticks: i64) -> f64 {
    #[allow(clippy::cast_precision_loss, reason = "nobody waits that long")]
    let ticks = ticks as f64;
    ticks / 20.0
}

/// A number with at most two digits behind the point.
pub fn number(number: f64) -> Message {
    let shown = ((number * 100.0).round() / 100.0).to_string();
    let digits = shown.split_once('.').map_or(0, |(_, behind)| behind.len());
    Message::decimal(number, digits)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn a_border_is_changed_piece_by_piece() {
        let town = Town::new("border", &["Arena"]);
        let typed = |line: &str| {
            let console = Somebody::console(town.seen());
            let line = format!("/worlds worldborder {line}");
            let told = type_line(COMMANDS, &line, &console, &english()).lines;
            if told.is_empty() { town.told() } else { told }
        };
        assert_eq!(typed("set 100 arena"), ["Arena is not loaded."]);
        town.open("arena", 1);
        for (line, answer) in [
            (
                "set 100 arena",
                "The border of Arena is 100 blocks wide now.",
            ),
            (
                "add 50 10s arena",
                "The border of Arena will be 150 blocks wide in 10 seconds.",
            ),
            (
                "add -20 arena",
                "The border of Arena is 130 blocks wide now.",
            ),
            (
                "center -5.5 7 arena",
                "The border of Arena has its centre at -5.5, 7 now.",
            ),
            (
                "damage amount 1.5 arena",
                "Outside the border of Arena each block costs 1.5 health per second now.",
            ),
            (
                "damage buffer 3 arena",
                "The first 3 blocks outside the border of Arena do not hurt now.",
            ),
            (
                "warning distance 9 arena",
                "In Arena players are warned from 9 blocks before the border now.",
            ),
            (
                "warning time 30s arena",
                "In Arena players are warned 30 seconds before the border reaches them now.",
            ),
            (
                "add -200 arena",
                "The border must be 1 to 59999968 blocks wide.",
            ),
        ] {
            assert_eq!(typed(line), [answer], "{line}");
        }
        let told = [
            "Border of Arena",
            "Width: 130 blocks",
            "Centre: -5.5, 7",
            "Damage: 1.5 per block and second, from 3 blocks outside",
            "Warning: 9 blocks or 30 seconds before",
        ];
        assert_eq!(typed("get arena"), told);
        assert!(typed("set 5 9999999d arena")[0].starts_with("Must be a time"));
    }
}
