//! What makes the terrain of a world, as `create` and `import` take it.

use soulkit::command::kind::Choice;
use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulworlds_core::name::Key;

use crate::{SoulWorlds, list};

/// The game's own terrains. The first one is the usual one, which stands for nothing in an entry.
pub const WORLD_TYPE: Choice<&str> = Choice(&[
    (&["normal"], ""),
    (&["flat"], "flat"),
    (&["amplified"], "amplified"),
    (&["large_biomes", "largebiomes"], "large_biomes"),
]);

/// What stands in front of the names of generators that plugins bring.
const OF_PLUGINS: [&str; 2] = ["plugin:", "bukkit:"];

/// A generator: one of the server's own, a plugin's, or the key of a dimension that has one.
#[derive(Clone, Copy, Debug)]
pub struct Generator;

impl Kind<SoulWorlds> for Generator {
    type Value = Box<str>;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Box<str>, Fault> {
        let mut own = list::GENERATORS.iter().map(|(name, _)| *name);
        if let Some(own) = own.find(|own| own.eq_ignore_ascii_case(text)) {
            return Ok(if own == "normal" { "" } else { own }.into());
        }
        let mut plugins = OF_PLUGINS.iter();
        let of_plugin = plugins.find_map(|kind| text.strip_prefix(kind));
        let is_key = || Key::parse(text).is_some_and(|key| key.as_str() == text);
        let is_known =
            of_plugin.map_or_else(is_key, |name| !name.is_empty() && !name.starts_with(':'));
        if is_known {
            return Ok(text.into());
        }
        Err(Fault::all(
            text,
            Message::new("world.new.no-generator").arg(text),
        ))
    }

    fn suggest(&self, caller: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        for (name, _) in list::GENERATORS {
            offers.add(name);
        }
        for used in list::generators_in_use(&caller.own().view) {
            offers.add(used);
        }
    }

    fn explain(&self) -> Message {
        Message::new("world.new.generator")
    }
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Somebody;

    use super::*;
    use crate::testing::Town;

    #[test]
    fn own_ones_plugins_and_dimensions_are_told_apart() {
        let anna = Somebody::player(Town::new("generator", &[]).seen());
        let read = |text| Generator.parse(text, &anna).ok();
        for (typed, kept) in [
            ("normal", ""),
            ("VOID", "void"),
            ("plugin:sky:high", "plugin:sky:high"),
            ("bukkit:Terra:overworld", "bukkit:Terra:overworld"),
            ("sky:islands", "sky:islands"),
        ] {
            assert_eq!(read(typed).as_deref(), Some(kept), "{typed}");
        }
        for wrong in ["", "Terra", "Terra:overworld", "plugin:", "bukkit::x"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
