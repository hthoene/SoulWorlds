//! The settings of `config.toml`. A new one is an entry here; the file, its comments, its checks and
//! the defaults come from that.

use soulkit::config::{Choice, Colors, List, Rule, Section, Switch, Text, Value, Whole};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::{api_settings, message_settings, settings};

use crate::group::{Share, Shares};
use crate::name::Key;

/// The name of the file.
pub const FILE: &str = "config.toml";

settings! {
    /// SoulWorlds' settings. A wrong value is reported with its line, and its default stays in force.
    pub struct Settings {
        parts: Parts,
        commands: Commands,
        command: Typing,
        spawn: Joining,
        world: Worlds,
        teleport: Teleport,
        netherportals: NetherPortals,
        portals: Portals,
        inventories: Inventories,
        deleted_worlds: DeletedWorlds,
        files: FileWork,
        limits: Limits,
        api: Api,
        messages: Messages,
        colors: Colors,
        misc: Misc,
    }
}

settings! {
    /// Whole parts of SoulWorlds. One that is off has no commands and costs nothing.
    pub struct Parts {
        /// Links between worlds for Nether and End portals.
        netherportals: bool = true => Switch; mark(power) restart,
        /// Boxes in worlds that do something with whoever enters them.
        portals: bool = true => Switch; mark(power) restart,
        /// Inventories, health, experience and more of their own for groups of worlds.
        inventories: bool = true => Switch; mark(power) restart,
    }
}

settings! {
    /// The names of the commands.
    pub struct Commands {
        /// Whether /worlds also answers to /wo. A name another plugin has already taken stays with it.
        short_names: bool = true => Switch; mark(careful) restart,
        /// Further names for /worlds, for players who are used to something else, such as ["welten"].
        extra_names: Vec<String> = Vec::new() => List(CommandName, 20); mark(careful) restart,
    }
}

settings! {
    /// How commands understand what is typed.
    pub struct Typing {
        /// Whether a world can be named by its alias as well.
        resolve_alias_name: bool = true => Switch; mark(normal),
        /// Whether only the names of worlds are suggested where a destination is typed, instead of
        /// every kind of destination.
        simplified_destination_tab_completion: bool = false => Switch; mark(normal),
        /// Who is asked before something that cannot be taken back: "enable" for everybody,
        /// "player_only", "disable_command_blocks" and "disable_console" for all but those, or
        /// "disable" for nobody.
        confirm_mode: ConfirmMode = ConfirmMode::Everybody => CONFIRM_MODES; mark(careful),
        /// Whether the answer needs the number of three digits that the question shows.
        use_confirm_otp: bool = true => Switch; mark(careful),
        /// How many seconds a question waits for its answer.
        confirm_timeout: u32 = 30 => Whole(1, 3600); mark(normal) unit "s",
    }
}

settings! {
    /// Where players appear who join and who have died.
    pub struct Joining {
        /// Whether new players begin at first-spawn-location.
        first_spawn_override: bool = false => Switch; mark(careful),
        /// A destination, such as "arena", "a:hub" or "e:arena:10,64,-3".
        first_spawn_location: String = String::new() => Text; mark(careful),
        /// Whether everybody begins at join-destination each time they join. Those with
        /// soulworlds.bypass.joinlocation appear where they have left.
        enable_join_destination: bool = false => Switch; mark(careful),
        /// A destination as well.
        join_destination: String = String::new() => Text; mark(careful),
        /// How many seconds the login waits at most for a world that is being loaded and for a safe
        /// place. After that players appear at the spawn of the main world.
        wait_on_join: u32 = 5 => Whole(1, 20); mark(careful) unit "s",
        /// Whether those who have died in a Nether or an End come back in the world it belongs to by its
        /// name. The property respawn-world of the world goes first, and beds and respawn anchors
        /// before that.
        default_respawn_in_overworld: bool = true => Switch; mark(careful),
        /// Whether all others come back in the world they have died in. Without it the server decides.
        default_respawn_within_same_world: bool = true => Switch; mark(careful),
        /// Whether they come back at its spawn even if they have a respawn point there that does not
        /// count where they have died.
        enforce_respawn_at_world_spawn: bool = true => Switch; mark(careful),
        /// Whether they come back scattered around the spawn, as far as the game rule respawn_radius
        /// says.
        apply_respawn_radius: bool = true => Switch; mark(careful),
    }
}

settings! {
    /// How players are taken somewhere.
    pub struct Teleport {
        /// Whether the permission for a kind of destination is not enough, and the one for the very
        /// destination is needed as well: soulworlds.teleport.self.w and soulworlds.teleport.self.w.arena.
        use_finer_teleport_permissions: bool = true => Switch; mark(power),
        /// What happens to who rides on a player and to what the player rides. "default": what the
        /// server does. "dismount_passengers", "dismount_vehicle" and "dismount_all": these get off
        /// before. "retain_passengers", "retain_vehicle" and "retain_all": these come along, all
        /// others get off. Other players on the same vehicle always get off.
        passenger_mode: PassengerMode = PassengerMode::Server => PASSENGER_MODES; mark(careful),
        /// How many players one command takes somewhere at most.
        concurrent_teleport_limit: u32 = 50 => Whole(1, 10_000); mark(careful) unit "players",
        /// Whether access, player limit, entry fee and blacklist of a world also hold for teleports of
        /// other plugins and of the game.
        teleport_intercept: bool = true => Switch; mark(power),
        /// How many blocks to each side a safe place is looked for. 0: only right there.
        // SoulKit looks no farther, so that it takes nine chunks at most.
        safe_location_horizontal_search_radius: u32 = 3 => Whole(0, 16); mark(careful) unit "blocks",
        /// The same up and down.
        safe_location_vertical_search_radius: u32 = 3 => Whole(0, 4096); mark(careful) unit "blocks",
        /// Whether a safe place is looked for with destinations that name a block (e: and ca:) as well.
        check_exact: bool = false => Switch; mark(careful),
        /// How many seconds a journey waits for a world and its chunks before it is given up.
        wait_at_most: u32 = 20 => Whole(1, 600); mark(careful) unit "s",
    }
}

settings! {
    /// Where Nether and End portals lead.
    pub struct NetherPortals {
        portal_auto_link_when: AutoLink,
        portal: PortalSearch,
        /// Whether the portal out of an End leads to the linked world: to the bed or respawn anchor if
        /// that is there, else to its spawn. Without it everybody goes where the server sends them.
        handle_end_exit_respawn: bool = true => Switch; mark(careful),
        /// Whether players are pushed out of a Nether portal that does not take them anywhere.
        bounceback: bool = true => Switch; mark(careful),
        /// Whether beings, things and vehicles go through the portals of linked worlds as well.
        teleport_entities: bool = true => Switch; mark(careful),
        /// Whether players are told that a portal is switched off.
        send_disabled_portal_message: bool = true => Switch; mark(normal),
        /// Whether players are told that a portal leads to no world.
        send_no_destination_message: bool = true => Switch; mark(normal),
        /// Whether blocks that give way to the platform in an End drop what they are made of. In the
        /// main End the server decides.
        end_platform_drop_blocks: bool = true => Switch; mark(careful),
    }
}

settings! {
    /// Which worlds belong together by their names, as long as nobody links them otherwise: the
    /// world arena, its Nether arena_nether and its End arena_the_end.
    pub struct AutoLink {
        nether: NetherNames,
        end: EndNames,
    }
}

settings! {
    /// What is before and behind the name of a world in that of its Nether. With both empty no names
    /// are compared.
    pub struct NetherNames {
        /// What the name of the Nether begins with.
        prefix: String = String::new() => Text; mark(careful),
        /// What it ends with.
        suffix: String = "_nether".into() => Text; mark(careful),
    }
}

settings! {
    /// The same for its End.
    pub struct EndNames {
        /// What the name of the End begins with.
        prefix: String = String::new() => Text; mark(careful),
        /// What it ends with.
        suffix: String = "_the_end".into() => Text; mark(careful),
    }
}

settings! {
    /// How the way out of a Nether portal is found.
    pub struct PortalSearch {
        /// Whether custom-portal-search-radius counts. Without it the game's own numbers do: 16 blocks
        /// in a Nether and 128 elsewhere.
        use_custom_portal_search: bool = false => Switch; mark(careful),
        /// How many blocks around an existing portal is looked for before a new one is built.
        custom_portal_search_radius: u32 = 128 => Whole(1, 512); mark(careful) unit "blocks",
    }
}

settings! {
    /// Boxes that do something with whoever enters them.
    pub struct Portals {
        portal_creation: PortalCreation,
        portal_usage: PortalUsage,
    }
}

settings! {
    /// How portals are made.
    pub struct PortalCreation {
        /// With what the two corners are clicked. If SoulEdit is there, its own wand is used.
        wand_material: String = "minecraft:wooden_pickaxe".into() => Id; mark(normal),
        /// Whether buckets and flint and steel fill portals, for those with
        /// soulworlds.portal.fill.<portal>.
        bucket_filling: bool = true => Switch; mark(careful),
        /// What the block that is clicked while filling may be, such as ["minecraft:obsidian"].
        /// Empty: anything.
        frame_materials: Vec<String> = Vec::new() => List(Id, 1000); mark(careful),
        /// Whether the purple blocks go when their portal is removed.
        clear_on_remove: bool = false => Switch; mark(careful),
        /// With more blocks than this a portal is made only after a question, and not filled.
        ask_above: u32 = 100_000 => Whole(1, 10_000_000); mark(careful) unit "blocks",
    }
}

settings! {
    /// What happens in portals.
    pub struct PortalUsage {
        /// Whether players need soulworlds.portal.access.<portal>.
        enforce_portal_access: bool = true => Switch; mark(power),
        /// Whether players are told that they may not use a portal.
        send_no_permission_messages: bool = true => Switch; mark(normal),
        /// How many milliseconds after the last portal the next one works.
        portal_cooldown: u32 = 1000 => Whole(0, 3_600_000); mark(normal) unit "ms",
        /// Whether a portal that does nothing yet and is filled with purple blocks leads where a Nether
        /// portal would lead.
        portals_default_to_nether: bool = false => Switch; mark(careful),
        /// Whether the picture of a player sways while a journey through a portal takes its time.
        nether_animation: bool = true => Switch; mark(normal),
        /// Whether vehicles go through portals, with everybody in them. Without players only if the
        /// portal has teleport-non-players. Without this setting nothing happens to who rides.
        teleport_vehicles: bool = false => Switch; mark(careful),
        /// Whether living beings go through portals that have teleport-non-players.
        teleport_entities: bool = false => Switch; mark(careful),
    }
}

/// What happens to passengers and vehicles of somebody who is taken somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassengerMode {
    /// What the server does.
    Server,
    /// Who rides on the player gets off.
    DismountPassengers,
    /// The player gets off.
    DismountVehicle,
    /// Both.
    DismountAll,
    /// Who rides on the player comes along, the vehicle stays.
    RetainPassengers,
    /// The vehicle comes along, who rides on the player stays.
    RetainVehicle,
    /// Both come along.
    RetainAll,
}

const PASSENGER_MODES: Choice<PassengerMode> = Choice(&[
    ("default", PassengerMode::Server),
    ("dismount_passengers", PassengerMode::DismountPassengers),
    ("dismount_vehicle", PassengerMode::DismountVehicle),
    ("dismount_all", PassengerMode::DismountAll),
    ("retain_passengers", PassengerMode::RetainPassengers),
    ("retain_vehicle", PassengerMode::RetainVehicle),
    ("retain_all", PassengerMode::RetainAll),
]);

impl PassengerMode {
    /// Whether who rides on the player gets off before.
    pub const fn drops_passengers(self) -> bool {
        matches!(
            self,
            Self::DismountPassengers | Self::DismountAll | Self::RetainVehicle
        )
    }

    /// Whether the player gets off before.
    pub const fn drops_vehicle(self) -> bool {
        matches!(
            self,
            Self::DismountVehicle | Self::DismountAll | Self::RetainPassengers
        )
    }

    /// Whether something has to be taken along that the server would leave behind.
    pub const fn keeps(self) -> bool {
        matches!(
            self,
            Self::RetainPassengers | Self::RetainVehicle | Self::RetainAll
        )
    }
}

/// Who is asked before something that cannot be taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmMode {
    /// Everybody.
    Everybody,
    /// Only players.
    Players,
    /// Everybody but command blocks.
    NotBlocks,
    /// Everybody but the console.
    NotConsole,
    /// Nobody.
    Nobody,
}

const CONFIRM_MODES: Choice<ConfirmMode> = Choice(&[
    ("enable", ConfirmMode::Everybody),
    ("player_only", ConfirmMode::Players),
    ("disable_command_blocks", ConfirmMode::NotBlocks),
    ("disable_console", ConfirmMode::NotConsole),
    ("disable", ConfirmMode::Nobody),
]);

settings! {
    /// What players have for themselves in each world or group of worlds. The groups stand in
    /// groups.toml.
    pub struct Inventories {
        share_handling: ShareHandling,
        sharables: Sharables,
    }
}

settings! {
    /// Which of it belongs to whom.
    pub struct ShareHandling {
        /// Whether players with soulworlds.inventories.bypass.world.<world> or
        /// soulworlds.inventories.bypass.group.<group> keep what they carry there. Operators have all
        /// permissions.
        enable_bypass_permissions: bool = false => Switch; mark(power),
        /// Whether each game mode has inventories of its own, in every group and world.
        enable_gamemode_share_handling: bool = false => Switch; mark(power),
        /// Whether worlds without a group count to the group default.
        default_ungrouped_worlds: bool = false => Switch; mark(power),
        /// Whether what stands in active-optional-shares also counts for worlds without a group that
        /// shares it.
        use_optionals_for_ungrouped_worlds: bool = true => Switch; mark(power),
        /// What does nothing until it stands here: "last_location" leads players to where they were last
        /// in a world or group.
        active_optional_shares: Vec<Share> = Vec::new() => List(OptionalShare, 8); mark(power),
    }
}

impl ShareHandling {
    /// The optional ones that are switched on.
    pub fn active(&self) -> Shares {
        self.active_optional_shares.iter().copied().collect()
    }
}

settings! {
    /// Single shares.
    pub struct Sharables {
        /// Whether whoever dies in a world has no last location there any more.
        reset_last_location_on_death: bool = false => Switch; mark(careful),
        /// Whether every journey into a world leads to the last location there. Without it only the
        /// destination ll:<world> does.
        apply_last_location_for_all_teleports: bool = true => Switch; mark(careful),
    }
}

api_settings! {
    /// What other plugins can do with SoulWorlds, as docs/api.md in its repository describes it.
    pub struct Api {
        /// Whether placeholders such as %soulworlds_alias% are filled in, for scoreboards and chat
        /// plugins. Those that begin with multiverse-core_ and multiverse-inventories_ are as well, as
        /// long as no other plugin does it.
        placeholders: bool = true => Switch; mark(normal),
    }
}

settings! {
    /// What fits nowhere else.
    pub struct Misc {
        /// What the console is told, to look for a mistake. 0: nothing. 1: which worlds change.
        /// 2: also which handlers are awake then. 3: also when worlds.toml is written.
        global_debug: u32 = 0 => Whole(0, 3); mark(normal),
    }
}

settings! {
    /// How worlds become known and are worked on, and who may go there.
    pub struct Worlds {
        /// Whether players need soulworlds.access.<world> to go to a world.
        enforce_access: bool = false => Switch; mark(power),
        /// Whether the main world, its Nether and its End are known from the start.
        auto_import_default_worlds: bool = true => Switch; mark(careful),
        /// Whether worlds other plugins or the server's own settings load become known by themselves.
        auto_import_3rd_party_worlds: bool = true => Switch; mark(careful),
        /// Worlds of other plugins that never become known by themselves, by name or key. * stands for
        /// anything, such as ["plot_*"].
        auto_import_ignore: Vec<String> = Vec::new() => List(Text, 1000); mark(careful),
        /// How many worlds are made beside each other. Further ones wait.
        create_limit_at_once: u32 = 1 => Whole(1, 16); mark(careful),
        /// How many worlds are loaded at most besides the main one, its Nether and its End. If somebody
        /// wants to go to a further one, the world goes that is empty the longest. 0: any number.
        most_loaded: u32 = 0 => Whole(0, 100_000); mark(careful),
        /// Whether nobody can join until all worlds are loaded that are loaded at the start. Without it
        /// the server opens as soon as the main world is there, and the others follow.
        wait_for_worlds: bool = false => Switch; mark(power) restart,
        /// Whether players get the game mode of the world they come to.
        enforce_gamemode: bool = true => Switch; mark(careful),
        /// Whether players can fly in a world only if its property allow-flight says so. Creative and
        /// spectator mode always can.
        enforce_flight: bool = true => Switch; mark(careful),
        /// How many ticks after the arrival both happen. 0: at once.
        gamemode_and_flight_enforce_delay: u32 = 10 => Whole(0, 1200); mark(careful) unit "ticks",
        /// Whether the ticks between two rounds of natural spawning that a world has for a kind of beings
        /// are handed to the server. Without it they are left to other plugins.
        apply_entity_spawn_rate: bool = true => Switch; mark(careful),
        /// The same for how many of a kind there may be.
        apply_entity_spawn_limit: bool = true => Switch; mark(careful),
        /// Whether beings that may not appear in a world are removed each time it is loaded.
        auto_purge_entities: bool = false => Switch; mark(power),
    }
}

settings! {
    /// Worlds that are deleted or made anew are kept for a while, so that /worlds restore can bring
    /// them back.
    pub struct DeletedWorlds {
        /// How many hours they are kept. 0: a deleted world is gone at once, and the old state of one that
        /// is made anew goes as soon as the new one is there.
        keep_for: u32 = 24 => Whole(0, 87_600); mark(power) unit "h",
        /// How many gigabytes they take together at most. The oldest go first, but the newest never within
        /// its first hour. 0: no limit.
        at_most: u32 = 20 => Whole(0, 1_000_000); mark(power) unit "GB",
    }
}

settings! {
    /// Work on the folders of worlds.
    pub struct FileWork {
        /// How many megabytes a second are copied at most, so that saving the other worlds is not held up.
        /// 0: no limit. A change counts for the next copy of a loaded world, at once for others.
        copy_speed: u32 = 200 => Whole(0, 100_000); mark(careful) unit "MB/s",
    }
}

settings! {
    /// How much SoulWorlds does at a time.
    pub struct Limits {
        /// How many milliseconds of a tick work on many beings takes at most. The rest goes on in the
        /// next tick.
        tick_time: u32 = 2 => Whole(1, 50); mark(careful) unit "ms",
    }
}

message_settings! {
    pub struct Messages for "SoulWorlds" {}
}

/// The first word of a command, without the slash.
#[derive(Clone, Copy, Debug)]
struct CommandName;

impl Rule for CommandName {
    type Value = String;

    fn read(&self, value: &Value<'_>) -> Result<String, Message> {
        let is_known = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-');
        let name = value.as_str().filter(|name| {
            let length = name.len();
            (1..=32).contains(&length) && name.bytes().all(is_known)
        });
        let name = name.map(str::to_owned);
        name.ok_or_else(|| Message::new("settings.not-a-command"))
    }

    fn write(&self, value: &String) -> String {
        format!("\"{value}\"")
    }
}

/// The name of a share that has to be switched on.
#[derive(Clone, Copy, Debug)]
struct OptionalShare;

impl Rule for OptionalShare {
    type Value = Share;

    fn read(&self, value: &Value<'_>) -> Result<Share, Message> {
        let name = value.as_str().unwrap_or_default();
        let share = Share::named(name).filter(|share| share.is_optional());
        share.ok_or_else(|| Message::new("settings.not-optional").arg(name))
    }

    fn write(&self, value: &Share) -> String {
        format!("\"{}\"", value.name())
    }
}

/// The id of an item or block, also without `minecraft:`.
#[derive(Clone, Copy, Debug)]
struct Id;

impl Rule for Id {
    type Value = String;

    fn read(&self, value: &Value<'_>) -> Result<String, Message> {
        let id = value.as_str().and_then(Key::parse);
        id.map(|id| id.to_string())
            .ok_or_else(|| Message::new("settings.not-an-id"))
    }

    fn write(&self, value: &String) -> String {
        format!("\"{value}\"")
    }
}

/// A setting as it stands in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting {
    /// Its whole key, such as `messages.prefix`.
    pub key: String,
    /// Its value with the signs of the file.
    pub value: String,
    /// What it does, on one line.
    pub about: String,
}

/// Every setting, in the order of the file.
pub fn all(settings: &Settings) -> Vec<Setting> {
    let parts = settings.parts("").into_iter();
    let entries = parts.flat_map(|part| {
        let path = part.path;
        let entries = part.entries.into_iter();
        entries.map(move |entry| Setting {
            key: format!("{path}.{}", entry.name),
            value: entry.value,
            about: one_line(entry.about),
        })
    });
    entries.collect()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The settings with another value for one of them, typed with or without the quotes and brackets
/// of the file.
pub(crate) fn with(settings: &Settings, key: &str, typed: &str) -> Result<Settings, Vec<Problem>> {
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let list: Vec<_> = typed.split(',').map(|one| quoted(one.trim())).collect();
    let ways = [
        typed.to_owned(),
        quoted(typed),
        format!("[{}]", list.join(", ")),
    ];
    let mut wrong = Vec::new();
    for value in ways {
        let line = format!("{key} = {value}");
        let (read, mut problems) = Settings::read_over(settings, FILE, &line);
        if problems.is_empty() {
            return Ok(read);
        }
        // What is no TOML at all has no key; what the rule says about a value is worth more.
        problems.retain(|problem| !problem.key.is_empty());
        if wrong.is_empty() {
            wrong = problems;
        }
    }
    for problem in &mut wrong {
        problem.line = None;
    }
    Err(wrong)
}

#[cfg(test)]
mod tests {
    use soulkit::testing::check_settings;

    use super::*;

    #[test]
    fn every_setting_is_explained_and_reads_its_own_default() {
        check_settings::<Settings>();
    }

    #[test]
    fn a_setting_is_typed_with_or_without_the_signs_of_the_file() {
        let default = Settings::default();
        let with = |key, typed| with(&default, key, typed);
        let read = with("command.resolve-alias-name", "false").unwrap();
        assert!(!read.command.resolve_alias_name);
        for typed in ["Welt \"1\"", "\"Welt \\\"1\\\"\""] {
            assert_eq!(
                with("messages.prefix", typed).unwrap().messages.prefix,
                "Welt \"1\""
            );
        }
        for typed in ["welten,mondes", "[\"welten\", \"mondes\"]"] {
            let read = with("commands.extra-names", typed).unwrap();
            assert_eq!(read.commands.extra_names, ["welten", "mondes"]);
        }
        let wrong = with("commands.extra-names", "Zwei Worte").unwrap_err();
        assert_eq!((wrong.len(), wrong[0].line), (1, None));
        assert!(with("command.resolve-alias-name", "maybe").is_err());
        assert!(with("no.such", "1").is_err());
    }
}
