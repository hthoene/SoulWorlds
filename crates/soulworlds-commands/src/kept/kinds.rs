//! Kept worlds as arguments.

use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulworlds_core::view::View;

use crate::SoulWorlds;

/// Kept worlds by `#number` or by the name they had: several if it means several.
#[derive(Clone, Copy, Debug)]
pub struct KeptWorlds {
    /// Whether `*` means all.
    pub or_all: bool,
}

impl Kind<SoulWorlds> for KeptWorlds {
    type Value = Vec<u64>;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Vec<u64>, Fault> {
        let kept = &caller.own().view.kept;
        let numbers: Vec<_> = if self.or_all && text == "*" {
            kept.all().iter().map(|kept| kept.number).collect()
        } else if let Some(number) = text.strip_prefix('#') {
            let number = number.parse().ok().and_then(|number| kept.find(number));
            number.iter().map(|kept| kept.number).collect()
        } else {
            kept.called(text).map(|kept| kept.number).collect()
        };
        if numbers.is_empty() {
            return Err(Fault::all(text, Message::new("kept.no-such").arg(text)));
        }
        Ok(numbers)
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        if self.or_all {
            offers.add("*");
        }
        let view: &View = &caller.own().view;
        let mut names: Vec<&str> = Vec::new();
        // The newest is most likely the one.
        for kept in view.kept.all().iter().rev() {
            offers.add(&format!("#{}", kept.number));
            if !names.contains(&&*kept.entry.name) {
                names.push(&kept.entry.name);
            }
        }
        for name in names {
            offers.add(name);
        }
    }

    fn explain(&self) -> Message {
        Message::new(if self.or_all {
            "kept.worlds-or-all"
        } else {
            "kept.worlds"
        })
    }
}
