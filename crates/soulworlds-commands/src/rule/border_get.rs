//! `/worlds worldborder get`: how the border is.

use soulkit::arguments;
use soulkit::command::Optional;
use soulkit::message::Message;
use crate::kind::KnownWorld;
use super::border;
use crate::{Command, SoulWorlds, WORLDS};
use soulworlds_core::name::Key;

arguments! {
    struct Input for SoulWorlds {
        world: Option<Key> = Optional(KnownWorld),
    }
}

pub const COMMAND: Command = Command::new(&["worldborder get"], border::NODE, |given, call| {
    let Input { world } = Input::read(given)?;
    border::look(call, world, |border, name| {
        let mut width = Message::new("rule.border.now").arg(border::number(border.width));
        if border.ticks > 0 {
            width = Message::new("rule.border.now-growing")
                .arg(border::number(border.width))
                .arg(border::number(border.target))
                .arg(border::number(border::seconds(border.ticks)));
        }
        let [x, z] = border.center.map(border::number);
        let lines = vec![
            Message::new("rule.border.title").arg(name).heading(),
            width,
            Message::new("rule.border.now-center").arg(x).arg(z),
            Message::new("rule.border.now-damage")
                .arg(border::number(border.damage))
                .arg(border::number(border.buffer)),
            Message::new("rule.border.now-warning")
                .arg(border.warning_blocks.to_string())
                .arg(border.warning_seconds.to_string()),
        ];
        Ok((None, lines))
    })
})
.within(&WORLDS)
.text("rule.border-get")
.takes(Input::PARAMS);
