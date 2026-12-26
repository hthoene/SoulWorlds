//! What SoulWorlds asks and tells on its own.

use soulkit_api::sdk::Uuid;
use soulkit_api::sdk::calls::Data;
use soulkit_api::{Event, Lines, Unknown, Value, Wrong, record, words};

words! {
    /// What has become of a world.
    pub enum What {
        /// It was made.
        Created = "created",
        /// It lay in its folder already and is known now.
        Imported = "imported",
        /// It is open.
        Loaded = "loaded",
        /// It is closed, and may be opened again.
        Unloaded = "unloaded",
        /// SoulWorlds does not know it any more. Its folder stays where it is.
        Removed = "removed",
        /// It is a new copy of the world `from`, with an identity of its own.
        Cloned = "cloned",
        /// It has new ground, but its old identity: what was built there is gone.
        Regenerated = "regenerated",
        /// Somebody has deleted it. With `kept` it can come back.
        Deleted = "deleted",
        /// A world that was kept is there again, perhaps under another name.
        Restored = "restored",
        /// A world that was kept is there again, in the place of the world `left`.
        Exchanged = "exchanged",
        /// A world that was kept is gone for good.
        Purged = "purged",
    }
}

words! {
    /// Why a world was kept.
    pub enum Was {
        /// Somebody has deleted it.
        Deleted = "deleted",
        /// It is how a world was before it got new ground, and has its identity.
        Regenerated = "regenerated",
        /// Another one has taken its place.
        Exchanged = "exchanged",
    }
}

record! {
    /// A world, as it was or is called.
    pub struct World {
        /// The name players type.
        name: String,
        /// The id for the server, `minecraft:arena`.
        world: String,
        /// The identity of its folder, which stays the same when the world is renamed, regenerated or
        /// deleted and restored. Missing as long as nobody has opened it.
        identity: Option<Uuid>,
    }
}

record! {
    /// Something is about to happen.
    #[non_exhaustive]
    pub struct Asked {
        /// What: `create`, `import`, `load`, `unload`, `remove`, `clone`, `regenerate`, `delete`,
        /// `restore`, `exchange` or `purge` for the world, `property` for one of its values, `travel` for
        /// a player who wants to go there, `portal` for one who has entered a portal there. There may be
        /// more one day.
        what: String,
        /// The number of this question, for `ask.refuse`.
        ask: u64,
        /// The player who wants it; with `travel` the one who goes, whoever has sent them. `None` for
        /// the console.
        player: Option<Uuid>,
        /// The name of the world.
        name: String,
        /// The id of the world.
        world: String,
        /// Its identity. Missing for a world that does not exist yet, or was never opened.
        identity: Option<Uuid>,
        /// With `clone`: the world that is copied. With `restore` and `exchange`: the kept world, as it
        /// was called. With `travel`: the world the player comes from.
        from: Option<World>,
        /// With `exchange`: the world that has to go for it.
        left: Option<World>,
        /// With `restore`, `exchange` and `purge`: the number of the kept world.
        back: Option<u64>,
        /// Why that one was kept.
        was: Option<Was>,
        /// With `property`: its name, as `/worlds modify` knows it, or `meta.<key>`.
        property: Option<String>,
        /// The value it shall have. `None` if it is to be removed.
        value: Option<String>,
        /// With `portal`, and with `travel` through one: its name.
        portal: Option<String>,
        /// With `portal`: what it does, such as `destination` or `command`.
        action: Option<String>,
    }
}

record! {
    /// Something has become of a world.
    #[non_exhaustive]
    pub struct WorldChanged {
        /// What.
        change: What,
        /// The player who has wanted it. `None` for the console and for SoulWorlds itself.
        player: Option<Uuid>,
        /// The name of the world.
        name: String,
        /// Its id.
        world: String,
        /// Its identity. Missing for one that was never opened.
        identity: Option<Uuid>,
        /// Whether it is open now.
        loaded: bool,
        /// With `cloned`: the world it is a copy of. With `restored` and `exchanged`: the world that has
        /// come back, as it was called when it went.
        from: Option<World>,
        /// With `exchanged`: the world that had to go. If it has the same identity, it was an older or
        /// newer state of the same world.
        left: Option<World>,
        /// The number under which the world that has gone is kept, so that it can come back:
        /// with `deleted`, `regenerated` and `exchanged`.
        kept: Option<u64>,
        /// With `restored`, `exchanged` and `purged`: the number the kept world had.
        back: Option<u64>,
        /// Why that one was kept.
        was: Option<Was>,
        /// With `deleted` and `purged`: whether no world is left with this identity, neither a known nor a
        /// kept one. Only then it is time to delete what belonged to it.
        last: bool = false,
        /// The number for `news.wait` and `news.done`. Missing where nobody is waited for: with worlds
        /// others load and unload.
        news: Option<u64>,
    }
}

record! {
    /// A property of a world has another value.
    #[non_exhaustive]
    pub struct PropertyChanged {
        /// The property, as `/worlds modify` knows it; `spawning.<kind>.<name>` for those of
        /// `/worlds entity-spawn-config`, `meta.<key>` for a text of `/worlds meta`.
        property: String,
        /// The player who has changed it. `None` for the console and for a file that was read again.
        player: Option<Uuid>,
        /// The name of the world.
        name: String,
        /// Its id.
        world: String,
        /// Its identity. Missing for one that was never opened.
        identity: Option<Uuid>,
        /// The value it had, as one types it.
        before: Option<String>,
        /// The value it has now. `None` for a text that is gone.
        value: Option<String>,
    }
}

record! {
    /// SoulWorlds has taken a player somewhere.
    #[non_exhaustive]
    pub struct Travelled {
        /// Who.
        player: Uuid,
        /// The name of the world they are in now.
        name: String,
        /// Its id.
        world: String,
        /// Its identity.
        identity: Option<Uuid>,
        /// The world they come from, perhaps the same.
        from: World,
        /// Where they have arrived.
        x: f64,
        /// The height.
        y: f64,
        /// The third coordinate.
        z: f64,
        /// The portal of SoulWorlds they went through.
        portal: Option<String>,
    }
}

record! {
    /// A portal has done something with a player.
    #[non_exhaustive]
    pub struct PortalUsed {
        /// Who.
        player: Uuid,
        /// The portal.
        portal: String,
        /// What it does: `destination`, `command` and so on. With `destination` the player has arrived.
        action: String,
        /// The name of the world the portal is in.
        name: String,
        /// Its id.
        world: String,
        /// Its identity.
        identity: Option<Uuid>,
    }
}

record! {
    /// A player has other things now.
    #[non_exhaustive]
    pub struct Dressed {
        /// Who.
        player: Uuid,
        /// The name of the world they are in.
        name: String,
        /// Its id.
        world: String,
        /// Its identity.
        identity: Option<Uuid>,
        /// The groups whose sets they have now. Empty if the world has everything for itself.
        groups: Vec<String>,
    }
}

/// Something is about to happen. Whoever cancels it keeps it from happening;
/// [`refuse`](crate::refuse) also says why.
pub const ASK: Event<Asked> = Event::of_lines(
    "soulworlds:ask",
    "Something is about to happen to a world or in it. Cancelling keeps it from happening.",
    asked,
)
.and_fields("soulworlds:ask-fields");

/// Something has become of a world, a moment ago.
pub const WORLD: Event<WorldChanged> = Event::of_lines(
    "soulworlds:world",
    "Something has become of a world.",
    changed,
)
.and_fields("soulworlds:world-fields");

/// Properties of a world have changed, one event for each.
pub const PROPERTY: Event<PropertyChanged> = Event::of_lines(
    "soulworlds:property",
    "A property of a world has another value.",
    property,
)
.and_fields("soulworlds:property-fields");

/// SoulWorlds has taken a player somewhere.
pub const TRAVEL: Event<Travelled> = Event::of_lines(
    "soulworlds:travel",
    "SoulWorlds has taken a player somewhere: by a command, a portal or a link between worlds.",
    travelled,
)
.and_fields("soulworlds:travel-fields");

/// A portal of SoulWorlds has done something with a player.
pub const PORTAL: Event<PortalUsed> = Event::of_lines(
    "soulworlds:portal",
    "A portal of SoulWorlds has done something with a player.",
    used,
)
.and_fields("soulworlds:portal-fields");

/// SoulWorlds has put away what a player carried and given them what belongs into their world.
pub const INVENTORY: Event<Dressed> = Event::of_lines(
    "soulworlds:inventory",
    "SoulWorlds has put away what a player carried and given them what belongs into the world or game \
     mode they have come to. It cannot be refused: refuse the journey instead.",
    dressed,
)
.and_fields("soulworlds:inventory-fields");

/// A value written as text.
fn read<T: Value>(lines: &Lines<'_>, key: &str) -> Result<Option<T>, Wrong> {
    let read = |text: String| T::read(&Data::from(text.as_str()), Unknown::Skipped);
    let read = lines.get(key).map(read).transpose();
    read.map_err(|wrong| wrong.within(key))
}

/// A number or a yes or no.
fn number<T: std::str::FromStr>(lines: &Lines<'_>, key: &str) -> Result<Option<T>, Wrong> {
    let read = lines.get(key).map(|text| text.parse());
    let read = read.transpose();
    read.map_err(|_| Wrong::new("it cannot be read").within(key))
}

fn need<T>(value: Option<T>, key: &str) -> Result<T, Wrong> {
    value.ok_or_else(|| Wrong::new("it is missing").within(key))
}

/// The world whose keys begin like this.
fn world(lines: &Lines<'_>, start: &str) -> Result<World, Wrong> {
    Ok(World {
        name: lines.need(&format!("{start}name"))?,
        world: lines.need(&format!("{start}world"))?,
        identity: read(lines, &format!("{start}identity"))?,
    })
}

fn other(lines: &Lines<'_>, start: &str) -> Result<Option<World>, Wrong> {
    let is_there = lines.behind(start).next().is_some();
    is_there.then(|| world(lines, start)).transpose()
}

fn was(lines: &Lines<'_>) -> Option<Was> {
    lines.get("was").map(|word| Was::from(word.as_str()))
}

fn asked(lines: &Lines<'_>) -> Result<Asked, Wrong> {
    let World {
        name,
        world,
        identity,
    } = world(lines, "")?;
    Ok(Asked {
        what: lines.need("what")?,
        ask: need(number(lines, "ask")?, "ask")?,
        player: read(lines, "player")?,
        name,
        world,
        identity,
        from: other(lines, "from-")?,
        left: other(lines, "left-")?,
        back: number(lines, "back")?,
        was: was(lines),
        property: lines.get("property"),
        value: lines.get("value"),
        portal: lines.get("portal"),
        action: lines.get("action"),
    })
}

fn changed(lines: &Lines<'_>) -> Result<WorldChanged, Wrong> {
    let World {
        name,
        world,
        identity,
    } = world(lines, "")?;
    Ok(WorldChanged {
        change: What::from(lines.need("change")?.as_str()),
        player: read(lines, "player")?,
        name,
        world,
        identity,
        loaded: need(number(lines, "loaded")?, "loaded")?,
        from: other(lines, "from-")?,
        left: other(lines, "left-")?,
        kept: number(lines, "kept")?,
        back: number(lines, "back")?,
        was: was(lines),
        last: number(lines, "last")?.unwrap_or(false),
        news: number(lines, "news")?,
    })
}

fn property(lines: &Lines<'_>) -> Result<PropertyChanged, Wrong> {
    let World {
        name,
        world,
        identity,
    } = world(lines, "")?;
    Ok(PropertyChanged {
        property: lines.need("property")?,
        player: read(lines, "player")?,
        name,
        world,
        identity,
        before: lines.get("before"),
        value: lines.get("value"),
    })
}

fn travelled(lines: &Lines<'_>) -> Result<Travelled, Wrong> {
    let from = world(lines, "from-")?;
    let World {
        name,
        world,
        identity,
    } = world(lines, "")?;
    let axis = |key: &str| need(number(lines, key)?, key);
    Ok(Travelled {
        player: need(read(lines, "player")?, "player")?,
        name,
        world,
        identity,
        from,
        x: axis("x")?,
        y: axis("y")?,
        z: axis("z")?,
        portal: lines.get("portal"),
    })
}

fn used(lines: &Lines<'_>) -> Result<PortalUsed, Wrong> {
    let World {
        name,
        world,
        identity,
    } = world(lines, "")?;
    Ok(PortalUsed {
        player: need(read(lines, "player")?, "player")?,
        portal: lines.need("portal")?,
        action: lines.need("action")?,
        name,
        world,
        identity,
    })
}

fn dressed(lines: &Lines<'_>) -> Result<Dressed, Wrong> {
    let World {
        name,
        world,
        identity,
    } = world(lines, "")?;
    let groups = lines.need("groups")?;
    let groups = groups.split(',').filter(|name| !name.is_empty());
    Ok(Dressed {
        player: need(read(lines, "player")?, "player")?,
        name,
        world,
        identity,
        groups: groups.map(str::to_owned).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "00000000-0000-0000-0000-000000000001";

    fn lines(text: &str) -> Lines<'_> {
        Lines::new(text.as_bytes()).unwrap()
    }

    #[test]
    fn events_are_read_from_their_lines() {
        let place = format!("name=Hall\nworld=minecraft:hall\nidentity={ID}\n");
        let from = "from-name=old\nfrom-world=minecraft:old\n";
        let text = format!("what=restore\nask=7\n{place}{from}back=3\nwas=deleted\n");
        let ask = ASK.read(&lines(&text)).unwrap();
        assert_eq!(
            (ask.ask, ask.back, ask.was),
            (7, Some(3), Some(Was::Deleted))
        );
        assert!(ask.player.is_none() && ask.left.is_none());
        assert_eq!(ask.from.unwrap().world, "minecraft:old");

        let left = format!("left-name=Hall\nleft-world=minecraft:hall\nleft-identity={ID}\n");
        let text = format!("change=exchanged\nplayer={ID}\n{place}{from}{left}kept=4\nback=3\n");
        let world = WORLD
            .read(&lines(&(text.clone() + "loaded=true\n")))
            .unwrap();
        assert_eq!((world.change, world.kept), (What::Exchanged, Some(4)));
        assert!(world.loaded && !world.last && world.left.unwrap().identity == world.identity);
        assert!(WORLD.read(&lines(&text)).is_err());

        let text = format!("property=alias\n{place}before=\nvalue=The\\nHall\n");
        let property = PROPERTY.read(&lines(&text)).unwrap();
        assert_eq!(property.value.as_deref(), Some("The\nHall"));
        let text = format!("player={ID}\n{place}{from}x=1.5\ny=64\nz=-2\nportal=gate\n");
        let travel = TRAVEL.read(&lines(&text)).unwrap();
        assert!(travel.x > 1.0 && travel.portal.as_deref() == Some("gate"));
        let text = format!("player={ID}\n{place}portal=gate\naction=command\n");
        assert_eq!(PORTAL.read(&lines(&text)).unwrap().action, "command");
        let read = |groups| {
            let text = format!("player={ID}\n{place}groups={groups}\n");
            INVENTORY.read(&lines(&text)).unwrap().groups
        };
        assert_eq!(
            (read(""), read("a,b")),
            (vec![], vec!["a".into(), "b".into()])
        );
    }
}
