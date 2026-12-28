//! What makes the terrain of a world, as `create` and `import` take it.

use serde_json::{Map, Value, json};
use soulkit::command::kind::Choice;
use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulworlds_core::name::Key;
use soulworlds_core::world::SINGLE_BIOME;

use crate::list::BUKKIT;
use crate::seen::Registered;
use crate::{SoulWorlds, list};

/// The game's own terrains. The first one is the usual one, which stands for nothing in an entry.
pub const WORLD_TYPE: Choice<&str> = Choice(&[
    (&["normal"], ""),
    (&["flat"], "flat"),
    (&["amplified"], "amplified"),
    (&["large_biomes", "largebiomes"], "large_biomes"),
]);

/// The terrain of a flat world nobody has said anything about, from the bottom up.
const USUAL_LAYERS: [(&str, u32); 3] = [("bedrock", 1), ("dirt", 2), ("grass_block", 1)];
const LAYERS: &str = "layers";
const BIOME: &str = "biome";

/// What stands in front of a biome that is everywhere.
const SINGLE: &str = "@single:";

const NATIVE: &str = "plugin:";
const JAVA: &str = "bukkit:";
/// What stands in front of the names of generators that plugins bring.
const OF_PLUGINS: [&str; 2] = [NATIVE, JAVA];

/// A generator: one of the server's own, a plugin's, or the key of a dimension that has one.
#[derive(Clone, Copy, Debug)]
pub struct Generator;

impl Kind<SoulWorlds> for Generator {
    type Value = Box<str>;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulWorlds>) -> Result<Box<str>, Fault> {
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
        // The original has nothing in front of them. Which ones there are for Java only their plugins
        // know, so the server says whether there is such a one.
        let name = text.split(':').next().unwrap_or(text);
        if of_plugin.is_none() && !name.is_empty() {
            let all = caller.own().server.generators();
            let is_native = |one: &Registered| one.name.strip_prefix(NATIVE) == Some(name);
            if all.iter().any(|one| one.name != BUKKIT && is_native(one)) {
                return Ok(format!("{NATIVE}{text}").into());
            }
            if all.iter().any(|one| one.name == BUKKIT) {
                return Ok(format!("{JAVA}{text}").into());
            }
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
        for one in list::registered(caller.own()) {
            offers.add(&one.name);
        }
        for used in list::generators_in_use(&caller.own().view) {
            offers.add(used);
        }
    }

    fn explain(&self) -> Message {
        Message::new("world.new.generator")
    }
}

/// The settings of a generator: a JSON object.
#[derive(Clone, Copy, Debug)]
pub struct Settings;

impl Kind<SoulWorlds> for Settings {
    type Value = Map<String, Value>;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Self::Value, Fault> {
        serde_json::from_str(text).map_err(|why| {
            let what = Message::new("world.new.not-settings");
            Fault::all(text, what.arg(Message::text(why.to_string())))
        })
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("world.new.settings")
    }
}

/// One biome for a whole world: `@single:<biome>`.
#[derive(Clone, Copy, Debug)]
pub struct Biome;

impl Kind<SoulWorlds> for Biome {
    type Value = Box<str>;

    fn parse(&self, text: &str, _: &dyn Caller<SoulWorlds>) -> Result<Box<str>, Fault> {
        let is_part = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-./:".contains(c);
        let biome = text.strip_prefix(SINGLE).map(str::to_ascii_lowercase);
        let biome = biome.filter(|biome| !biome.is_empty() && biome.chars().all(is_part));
        biome
            .map(Into::into)
            .ok_or_else(|| Fault::all(text, Message::new("world.new.not-a-biome")))
    }

    fn suggest(&self, _: &dyn Caller<SoulWorlds>, offers: &mut Offers<'_>) {
        offers.add(SINGLE);
    }

    fn explain(&self) -> Message {
        Message::new("world.new.biome")
    }
}

/// The generator and its settings for what somebody has typed about them. Whether there are such blocks
/// and such a biome, the server says.
pub fn with_settings(
    generator: Box<str>,
    settings: Option<Map<String, Value>>,
    biome: Option<&str>,
) -> Result<(Box<str>, Box<str>), Message> {
    let is_flat = &*generator == "flat";
    if settings.is_some() && !is_flat {
        return Err(Message::new("world.create.only-flat"));
    }
    let mut all = settings.unwrap_or_default();
    if let Some(biome) = biome {
        if !is_flat && !generator.is_empty() {
            return Err(Message::new("world.create.no-single-biome"));
        }
        if all.contains_key(BIOME) {
            return Err(Message::new("world.create.two-biomes"));
        }
        all.insert(BIOME.to_owned(), Value::from(biome));
        if is_flat && !all.contains_key(LAYERS) {
            let layers =
                USUAL_LAYERS.map(|(block, height)| json!({"block": block, "height": height}));
            all.insert(LAYERS.to_owned(), layers.as_slice().into());
        }
    }
    let settings = if all.is_empty() {
        Box::default()
    } else {
        Value::Object(all).to_string().into()
    };
    let is_single = biome.is_some() && !is_flat;
    Ok((
        if is_single {
            SINGLE_BIOME.into()
        } else {
            generator
        },
        settings,
    ))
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
            ("sky", "plugin:sky"),
            ("Terra", "bukkit:Terra"),
            ("Terra:overworld", "bukkit:Terra:overworld"),
        ] {
            assert_eq!(read(typed).as_deref(), Some(kept), "{typed}");
        }
        for wrong in ["", ":x", "plugin:", "bukkit::x"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
