//! `docs/reference.md`: written from the descriptions of everything, and compared with them.

use std::fmt::Write as _;

use soulkit::testing::Reference;
use soulworlds_core::group::{Share, Shares};
use soulworlds_core::outside::Placeholder;
use soulworlds_core::portal::Rules;
use soulworlds_core::settings::Settings;
use soulworlds_core::world::property::{self, Property, Spawn};

use crate::testing::english;
use crate::{
    COMMANDS, Command, admin, being, inventory, kept, link, list, modify, moving, portal, rule,
    travel, world,
};

/// The areas of [`COMMANDS`] in the order of the page.
const AREAS: [(&str, &str, &[&Command]); 12] = [
    ("Worlds", "", world::COMMANDS),
    ("Copying, making anew, deleting", KEPT, kept::COMMANDS),
    ("Travel", TRAVEL, travel::COMMANDS),
    ("Lists", "", list::COMMANDS),
    ("Properties", PROPERTIES, modify::COMMANDS),
    ("Portals between worlds", LINKS, link::COMMANDS),
    ("Portals", PORTALS, portal::COMMANDS),
    ("Inventories", INVENTORIES, inventory::COMMANDS),
    ("Beings", BEINGS, being::COMMANDS),
    ("Rules of the game and border", RULES, rule::COMMANDS),
    ("Moving over", MOVING, moving::COMMANDS),
    ("Administration", "", admin::COMMANDS),
];

const KEPT: &str = "\
A deleted world, and the old state of one that was made anew, is kept for a while and has a number
such as `#3`. Its name is free at once. `delete`, `regen`, `purge-deleted` and an exchange ask first.";

const PROPERTIES: &str = "Each world has its own. [Below](#properties-of-worlds) is what there is.";

const LINKS: &str = "\
Worlds that nobody has linked belong together by their names, such as `arena`, `arena_nether` and
`arena_the_end`. `np` is short for `netherportals`. Without `parts.netherportals` these commands do not
exist. Links are in `plugins/soulworlds/links.toml`.";

const PORTALS: &str = "\
Boxes that do something with whoever enters them. `p` is short for `portals`. If SoulEdit is there, its
selection is used and its wand, else the one of `/worlds portals wand`. [Below](#properties-of-portals)
is what a portal has besides `location` and `destination`. Without `parts.portals` these commands do not
exist. Portals are in `plugins/soulworlds/portals.toml`.";

const BEINGS: &str = "Kinds are `monster`, `animal`, `water_animal`, `water_ambient`, \
`water_underground_creature`, `ambient`, `axolotl` and `misc`, each with the properties [below](#properties-of-kinds-of-beings).";

const INVENTORIES: &str = "\
What a group [shares](#shares) is the same in all its worlds; everything else each world has for itself.
`bulkedit` asks first. It reaches players who are away as well, at their next visit, and
`bulkedit undo` takes it back for 24 hours, also after a restart. `modify` takes items out and puts
some in while the player goes on playing, and no item is there twice or lost.";

const RULES: &str = "\
The server keeps both itself, so they are not in `worlds.toml`. Rules of the game may be typed by the
names they had before, such as `keepInventory`. A time is a number of ticks, `10s` or `2d`.";

const MOVING: &str = "\
[Moving over from Multiverse](from-multiverse.md) says what comes and what does not. Everything stands in
`plugins/soulworlds/import-report.txt`.";

const ABOUT: &str = "\
Every command, permission, placeholder and setting of SoulWorlds. How to use them is in the pages
[for server operators](for-operators.md) and [for developers](for-developers.md), all rules and what is
still to come in the [specification](specification.md).

`<name>` has to be typed, `[name]` can be left out.";

const PERMISSIONS: &str = "Operators have all of them, nobody else has any.";

/// Permissions besides those of the commands themselves.
const EXTRA: &[(&str, &str)] = &[
    (
        "soulworlds.access",
        "With `.<world>` behind: going to this world, if `world.enforce-access` is on",
    ),
    (
        "soulworlds.bypass.gamemode",
        "With `.<world>` behind: keeping the own game mode there",
    ),
    (
        "soulworlds.bypass.joinlocation",
        "Appearing where one has left the game although there is a `spawn.join-destination`",
    ),
    (
        "soulworlds.bypass.playerlimit",
        "With `.<world>` behind: coming in although the world is full",
    ),
    (
        "soulworlds.inventories.bypass.group",
        "With `.<group>` behind: keeping what one carries in the worlds of the group, if \
         `inventories.share-handling.enable-bypass-permissions` is on",
    ),
    (
        "soulworlds.inventories.bypass.world",
        "With `.<world>` behind: the same for one world",
    ),
    (
        "soulworlds.exempt",
        "With `.<world>` behind: paying no entry fee",
    ),
    (
        "soulworlds.core.spawn.self",
        "with finer permissions also `.<world>`",
    ),
    ("soulworlds.core.spawn.other", "The same for others"),
    ("soulworlds.teleport.self", FINER),
    (
        "soulworlds.teleport.self.w",
        "Going to the spawn of a world",
    ),
    ("soulworlds.teleport.self.a", "Going to an anchor"),
    ("soulworlds.teleport.self.e", "Going to a place"),
    ("soulworlds.teleport.self.pl", "Going to a player"),
    (
        "soulworlds.teleport.self.ca",
        "Going to a place and being thrown from there",
    ),
    ("soulworlds.teleport.self.r", "Going to a respawn point"),
    ("soulworlds.teleport.self.p", "Going to a portal"),
    (
        "soulworlds.teleport.other",
        "The same as `soulworlds.teleport.self` for others",
    ),
    (
        "soulworlds.teleport.other.w",
        "Sending others to the spawn of a world",
    ),
    ("soulworlds.teleport.other.a", "Sending others to an anchor"),
    ("soulworlds.teleport.other.e", "Sending others to a place"),
    ("soulworlds.teleport.other.pl", "Sending others to a player"),
    (
        "soulworlds.teleport.other.ca",
        "Sending others to a place and having them thrown from there",
    ),
    (
        "soulworlds.teleport.other.r",
        "Sending others to a respawn point",
    ),
    ("soulworlds.teleport.other.p", "Sending others to a portal"),
    (
        "soulworlds.portal.access",
        "With `.<portal>` behind: using this portal, if `portals.portal-usage.enforce-portal-access` is on",
    ),
    (
        "soulworlds.portal.exempt",
        "With `.<portal>` behind: paying nothing for it",
    ),
    (
        "soulworlds.portal.fill",
        "With `.<portal>` behind: filling it with buckets and flint and steel, and emptying it",
    ),
];

const FINER: &str = "Only with the kind of the destination behind, as below. As long as \
`teleport.use-finer-teleport-permissions` is on, the one with the name is needed as well, such as \
`soulworlds.teleport.self.w.arena`; `soulworlds.teleport.self.w.*` gives all of a kind";

const TRAVEL: &str = "\
A destination is one of these:

- `arena`, `w:arena`, `w:arena:se`: the spawn of a world, perhaps with the direction to look
- `a:hub`: an anchor
- `e:arena:10,64,-3`, `e:arena:~,~5,~:0:90`: exactly there, `~` counts from the player, and pitch and
  yaw can follow; `e:@here` is where the player is
- `pl:Kim`: to a player
- `ca:arena:10,64,-3:-45:90:2`: there, and thrown with this pitch, yaw and speed
- `r:Kim`, `r:@self`: where somebody respawns
- `p:exit`, `p:exit:n`: the middle of a portal, perhaps with the direction to look
- `ll:arena`: where the player was last in this world, once the share `last_location` is switched on";

const SHARES: &str = "\
What belongs to a player, for `/worlds inventories` and `groups.toml`. A minus takes something out of
what stands before it: `all,-experience`. `last_location` does nothing until
`/worlds inventories toggle last_location` switches it on.";

/// Names that stand for several shares.
const BUNDLES: [&str; 7] = [
    "all",
    "stats",
    "inventory",
    "health",
    "air",
    "hunger",
    "experience",
];

const PLACEHOLDERS: &str = "\
What other plugins can write into their texts, such as those for chat, tab list or scoreboard. They are
about the world the player is in; with `_` and a name behind it about that world or group:
`%soulworlds_playercount_arena%`. Each is there under the name it has in Multiverse as well, with
`multiverse-core_` in front, and with `multiverse-inventories_` for those of groups.
`api.placeholders` switches all of them off.";

const SETTINGS: &str = "They are in `plugins/soulworlds/config.toml`.";

/// What each bundle holds, then the shares that are in none but `all`.
fn shares() -> impl Iterator<Item = [String; 2]> {
    let named = |name: &str| Shares::read([name]).unwrap();
    let stats = named("stats") | named("inventory");
    let bundles = BUNDLES.into_iter().map(move |name| {
        let held = Share::all().filter(|share| named(name).has(*share));
        let held = held.map(|share| format!("`{}`", share.name()));
        let held = match name {
            "all" => "everything".to_owned(),
            _ => held.collect::<Vec<_>>().join(", "),
        };
        [format!("`{name}`"), held]
    });
    let single = Share::all().filter(move |share| !stats.has(*share));
    bundles.chain(single.map(|share| [format!("`{}`", share.name()), "itself".to_owned()]))
}

/// A table of all properties, in the order of `/worlds info`.
fn properties() -> String {
    let mut table = "\
`/worlds modify [world] set <property> <value>` changes one, `add` and `remove` change a list, and
`reset` takes the default again. They are in `plugins/soulworlds/worlds.toml`.

| Property | Default | What it does |
|---|---|---|
"
    .to_owned();
    rows(&mut table, property::all());
    table
}

/// The same of portals.
fn portals() -> String {
    let mut table = "\
`/worlds portals modify [portal] <property> <value>` changes one.

| Property | Default | What it does |
|---|---|---|
"
    .to_owned();
    rows(&mut table, Rules::PROPERTIES);
    table
}

/// The same of what each kind of beings has.
fn spawning() -> String {
    let mut table = "\
`/worlds entity-spawn-config modify [world] <kind> set <property> <value>` changes one.

| Property | Default | What it does |
|---|---|---|
"
    .to_owned();
    rows(&mut table, Spawn::PROPERTIES);
    table
}

fn rows<T: Default + 'static>(
    table: &mut String,
    properties: impl IntoIterator<Item = &'static Property<T>>,
) {
    for property in properties {
        let default = match property.get(&T::default()) {
            default if default.is_empty() => String::new(),
            default => format!("`{default}`"),
        };
        let about = property.about.split_whitespace().collect::<Vec<_>>();
        let name = property.name();
        writeln!(table, "| `{name}` | {default} | {} |", about.join(" ")).unwrap();
    }
}

#[test]
fn the_reference_is_up_to_date() {
    let listed: usize = AREAS.iter().map(|(_, _, commands)| commands.len()).sum();
    assert_eq!(listed, COMMANDS.concat().len(), "an area is missing");

    let english = english();
    let mut page = Reference::new("Reference", ABOUT, &english);
    for (title, about, commands) in AREAS {
        page.section(title, about);
        page.commands(commands.iter().copied());
    }
    page.section("Properties of worlds", &properties());
    page.section("Properties of kinds of beings", &spawning());
    page.section("Properties of portals", &portals());
    page.section("Shares", SHARES);
    page.table(["Name", "What it holds"], shares());
    page.section("Placeholders", PLACEHOLDERS);
    let rows = Placeholder::ALL.iter();
    let rows = rows.map(|one| [format!("`%soulworlds_{}%`", one.name), one.about.to_owned()]);
    page.table(["Placeholder", "Value"], rows);
    page.section("Permissions", PERMISSIONS);
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    page.permissions(COMMANDS, EXTRA, "soulworlds", format!("{root}/crates"));
    page.section("Settings", SETTINGS);
    page.settings::<Settings>();
    page.check(format!("{root}/docs/reference.md"));
}
