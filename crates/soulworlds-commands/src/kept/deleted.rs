//! `/worlds deleted`: the worlds that can still be brought back.

use std::time::Duration;

use soulkit::arguments;
use soulkit::command::LongSetting;
use soulkit::command::kind::PAGE;
use soulkit::message::{Click, Message, Tone};
use soulworlds_core::kept::{Kept, Reason};
use soulworlds_core::view::View;
use soulworlds_core::work::size;

use super::restoring;
use crate::pages::{Filter, List, OneFilter};
use crate::{Command, SoulWorlds, WORLDS, look};

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

arguments! {
    struct Input for SoulWorlds {
        page: Option<usize> = LongSetting("page", Some('p'), PAGE),
        filter: Option<Filter> = LongSetting("filter", None, OneFilter),
    }
}

pub const COMMAND: Command = Command::new(&["deleted"], "soulworlds.core.restore", |given, call| {
    let Input { page, filter } = Input::read(given)?;
    let (view, now) = (&call.own().view, call.own().server.now());
    let newest_first = view.kept.all().iter().rev();
    let list = List {
        title: Message::new("kept.deleted.title"),
        lines: newest_first
            .map(|kept| {
                let entry = &kept.entry;
                let text = format!("#{} {} {}", kept.number, entry.name, entry.environment.word());
                (text, line(view, kept, now))
            })
            .collect(),
        nothing: Message::new("kept.deleted.none"),
        command: "/worlds deleted".to_owned(),
        page,
        filter,
    };
    list.answer(call)
})
.within(&WORLDS)
.text("kept.deleted")
.takes(Input::PARAMS);

/// A kept world with everything that tells it from others of its name.
pub fn line(view: &View, kept: &Kept, now: u64) -> Message {
    let entry = &kept.entry;
    let name = Message::text(format!("#{} {}", kept.number, entry.name));
    let name = name.tone(Tone::Accent).click(Click::Suggest(restoring(kept)));
    let kind = Message::new(look::kind(entry.environment));
    if kept.is_damaged {
        let damaged = Message::new("kept.deleted.damaged").tone(Tone::Error);
        return Message::dotted([name, kind, damaged]);
    }
    let since = Message::new(match kept.reason {
        Reason::Deleted => "kept.deleted.deleted",
        Reason::Regenerated => "kept.deleted.regenerated",
        Reason::Exchanged => "kept.deleted.exchanged",
    });
    let since = since.arg(span(now.saturating_sub(kept.since)));
    let until = kept.until(&view.settings.deleted_worlds);
    let left = until.map(|until| {
        // A minute after it was deleted there is still a whole day.
        let left = span(until.saturating_sub(now) + 5 * MINUTE);
        Message::new("kept.deleted.left").arg(left)
    });
    let parts = [Some(name), Some(kind), Some(since), left, Some(size(kept.bytes))];
    Message::dotted(parts.into_iter().flatten())
}

/// How long something is, without the minutes once it is an hour.
fn span(seconds: u64) -> Message {
    let unit = if seconds < HOUR { MINUTE } else { HOUR };
    let whole = (seconds / unit).max(1) * unit;
    Message::span(Duration::from_secs(whole))
}

#[cfg(test)]
mod tests {
    use soulkit::testing::{Somebody, type_line};

    use crate::COMMANDS;
    use crate::testing::{Town, english};

    #[test]
    fn the_newest_comes_first() {
        let town = Town::new("deleted", &[]);
        let typed = |line: &str| {
            let anna = Somebody::player(town.seen());
            type_line(COMMANDS, line, &anna, &english()).lines
        };
        assert_eq!(typed("/worlds deleted"), ["No world is kept."]);
        town.keep(1, "Arena", 3);
        town.keep(4, "arena", 0);
        town.keep(3, "lobby", 1);
        let all = [
            "Worlds that can be brought back",
            "#4 arena · normal · deleted 1 min ago · 1 d left · 1.5 MB",
            "#3 lobby · normal · deleted 1 h ago · 23 h left · 1.5 MB",
            "#1 Arena · normal · deleted 3 h ago · 21 h left · 1.5 MB",
        ];
        assert_eq!(typed("/worlds deleted"), all);
        assert_eq!(typed("/worlds deleted --filter arena").len(), 3);
    }
}
