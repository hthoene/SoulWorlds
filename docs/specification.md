# SoulWorlds: behaviour specification

This document says **what** SoulWorlds does, not how; that is in the [architecture plan](architecture.md). SoulWorlds replaces Multiverse ("the original") on Soulshale servers: Multiverse-Core and its add-ons Portals, NetherPortals, Inventories and SignPortals. Names of subcommands, properties and settings, defaults and effects follow what its users know; every description, algorithm and text here is our own. SoulWorlds deviates only for a compelling reason: licence, Soulshale, clearly better speed, or loss of data. Section 20 lists every such difference with its reason.

**The one demand above all others: nothing may hold up the server's tick.** The original does its work on worlds inside the tick, and everybody on the server waits for it (section 19.1 has times). Section 18 says for every operation what runs beside the tick and what does not.

State of the original, December 2026: Core 5.9.0, Portals 5.3.0, NetherPortals 5.1.0, Inventories 5.3.7, SignPortals 5.0.4. Only its public documentation was read, never its source. On 2026-12-24 all five ran on a test server and were watched from outside with scripted players; section 21.2 lists what was seen. Sign portals were not tried there.

## Contents

1. How to read the entries
2. Common rules
3. Worlds: what they are and where they lie
4. Creating, importing, loading, unloading
5. Copying, regenerating, deleting
6. Properties of a world
7. Destinations and teleports
8. Spawn, joining, respawning
9. Who may go where
10. Beings: what may spawn, removing them
11. Game rules, world border, information
12. Nether and End links
13. Portals
14. Inventories per group of worlds
15. Sign portals
16. Settings, storage, moving over from Multiverse
17. What SoulWorlds offers other plugins
18. Nothing holds up the tick
19. Goals
20. Differences from the original
21. Where the public documentation is silent or contradicts itself
22. SoulKit, our other plugins and the WASM build
23. The first version and what can come later
24. Licence
25. Decisions on the scope
26. Commands and permissions at a glance
27. Sources

---

## 1. How to read the entries

Commands look like this:

> **`/worlds clone <world> <new name> [--reset-gamerules]`** · `soulworlds.core.clone` · common · any

- `<x>` is required, `[x]` optional, `a | b` a choice, `--x` a switch that may stand anywhere behind the subcommand.
- **Importance:** `common` (most servers use it), `rare` (specialists).
- **Sender:** `any` (also the console), `world` (the console too, if it names a world), `player` (needs a body).
- **First version:** everything is meant for the first version unless it is marked *later*; section 23 gives the reasons.
- **[A]** marks an assumption: the public documentation is silent or unclear there. The text states what users expect.
- **[O1]**, **[O2]** … mark behaviour that was **observed** on a server with the original; section 21.2 lists the observations. Where they contradict the documentation, what was observed counts.
- **[ours]** marks an addition the original does not have.
- Letters in brackets such as [C] name the public page, see section 27.

Words used throughout:

- A world is **known** if SoulWorlds has an entry for it, and **loaded** if the server runs it at the moment.
- The **identity** of a world is the number the server gives it when it is made, and keeps in its folder. It says which world somebody's bed or last position belongs to; the name alone does not (5.5).
- A **kept** world is a deleted one, or the old state of a regenerated one, that can still be brought back (5.4).
- The **main world** is the server's own (`level-name`) with its Nether and End.
- A **group** is a set of worlds that share what a player carries (section 14).
- **Beside the tick** means on another thread, while the server goes on.

## 2. Common rules

### 2.1 Names of commands

The original's commands begin with `mv`, short for its name. Ours are not named after it.

| Ours | What | The original's |
|---|---|---|
| `/worlds …` | the command everybody uses | `/mv …` |
| `/wo …` | the same, short | `/mv …` |
| `/soulworlds …` | the same under the plugin's name; always works, also if another plugin owns the two above | `/mv …` |
| `/worlds portals …`, short `/wo p …` | portals | `/mvp …` |
| `/worlds netherportals …`, short `/wo np …` | links of Nether and End portals | `/mvnp …` |
| `/worlds inventories …`, short `/wo inv …` | groups and inventories | `/mvinv …` |
| `/wtp …` | `/worlds tp …` | `/mvtp …` |
| `/wspawn …` | `/worlds spawn …` | `/mvspawn …` |

- **What follows after these words is the original's, letter for letter.** Somebody who knows `/mv create arena normal --seed 5` types `/worlds create arena normal --seed 5`. One rule instead of a table to learn, and one tree of commands with one help.
- **Why not `/world`:** Soulshale's proxy uses it for personal worlds, and at least two other world plugins do. Taken as well, according to public command lists: `/mw`, `/myworlds`, `/wm`, `/worldmanager`, `/w` (Vanilla's whisper), `/wlist`, `/wcreate`, `/swm`; `/sw` is common for games. For `/worlds`, `/wo`, `/wtp` and `/wspawn` we found no other owner.
- If a plugin that loaded earlier owns one of the names, it keeps it (Soulshale skips the later one), and the console says which.
- `commands.short-names = false` switches `/wo`, `/wtp` and `/wspawn` off. `commands.extra-names` (empty by default) gives the main command further names an operator chooses, for a server whose players are used to something else. **[ours]**
- The original can also show old forms with the subcommand grown on, such as `/mvcreate` [CF]. We have none of them besides the two above.

### 2.2 Arguments

- Arguments are separated by spaces; quotes keep spaces together (aliases, messages). Two dashes start a switch; the documented one-letter forms work as well: `-r` for `--remove-players`, `-b` for `--bidirectional`, `-c`, `-f`, `-i`, `-a`.
- A missing, surplus or unknown argument is an error that names it and shows the usage. Nothing is changed then.
- Every argument has suggestions: worlds the sender may see, destinations, properties with fitting values, portals, groups, shares, generators, online players. With `command.simplified-destination-tab-completion` only names of worlds are suggested as destinations [CF].
- A world that is left out is the one the sender stands in; the console has to name one.

### 2.3 Which world is meant

- A world has a **name** (`arena`), a **key** (`minecraft:arena`) and perhaps an **alias** (`&aThe Arena`). Commands take each of them; the name wins over an alias. Aliases count only with `command.resolve-alias-name`, on by default [CF]; colours in them are ignored when comparing. If several worlds have the same alias, the first by name is meant.
- The dimensions of the main world are called by the server's usual names: `world`, `world_nether`, `world_the_end` for `level-name = world`. This is SoulKit's rule for all our plugins, so SoulGuard, SoulPlots and SoulEdit call a world the same.
- Upper and lower case do not matter.

### 2.4 Lists

- Lists come in pages of 8 lines in the chat and complete on the console. `--page <n>` and `--filter <text>` work everywhere the original has them; the filter is a part of the text or a regular expression [WN].
- A regular expression is limited in size and steps, so that nobody can hold up a thread with one. **[ours]**

### 2.5 Confirmation

> **`/worlds confirm [number]`** · `soulworlds.core.confirm` · common · any

- `delete`, `regen`, `purge-deleted`, `restore` over an existing world, and commands that change the inventories of many players ask first. The question names what will be lost: world, size on the disk, how many players have a last position or bed there. Counting them takes at most two seconds; if there are more files than that allows, it says "at least". **[ours: the size]**
- The answer needs a number of three digits and has to come within 30 seconds [O3]. A click on the question fills it in.
- `command.confirm-mode`: `enable` (everybody), `player_only`, `disable_command_blocks`, `disable_console`, `disable`. `command.use-confirm-otp` and `command.confirm-timeout` as in the original [CF].
- What was asked is checked again when it is confirmed: a world somebody has renamed, unloaded or entered since then leads to a new question. **[ours]**

### 2.6 Messages

- All texts are ours, in language files, English by default, the client's language where a file exists (here `messages.default-language` for everybody else). A changed text counts after `/worlds reload`; the original needs a restart [L].
- Messages follow the [chat design](https://github.com/hthoene/SoulKit/blob/main/docs/chat-design.md) of our plugins, not the colours of the original: the name in front, grey text, white values, gold for what can be clicked or typed, red refusals. The kind of a world stands as a word in its line, not as a colour. Sections `messages` and `colors` of the settings change name and colours.
- **Long work reports itself:** at once that it has begun, every few seconds how far it is if it takes longer than five seconds, and its end with the time it took. If the player has gone, the end is on the console.
- Colour codes in texts of operators (aliases, portal messages) are `&a` as in the original and hexadecimal `&#rrggbb`.

### 2.7 When something fails

- **`worlds.toml` cannot be read:** no world is loaded, unloaded, changed or deleted by SoulWorlds until it is repaired. The damaged file is never written over. The console names file, line and key. Players stay where they are; worlds the server has loaded itself stay loaded.
- **A world cannot be loaded** (folder missing, damaged, generator missing): the others load anyway. `list` shows it with the reason. Its entry stays.
- **An entry with a value we do not know** keeps it unchanged and does not apply it; it is named on the console.
- **`/worlds reload` with a faulty file:** the old settings stay in force.
- **The player data of somebody cannot be read:** see 14.7. Nothing of it is overwritten.

## 3. Worlds: what they are and where they lie

- One world is one dimension, as on Paper: `arena`, `arena_nether` and `arena_the_end` are three worlds that belong together by their names (12.1).
- **Names** consist of the letters a to z, digits, `_`, `-` and `.`. Capitals are kept for display; the key is in lower case, so `Arena` and `arena` cannot both exist **[O2]**. Spaces are refused with a hint at aliases **[O2]**.
- **Keys of other namespaces:** `/worlds create myplugin:arena normal` makes a world with this key [CR]. Its name is `myplugin_arena`.
- **Folder:** Soulshale keeps extra worlds as `<level-name>/dimensions/<namespace>/<name>/`, the place Paper 26 uses. A world in a folder of its own from older servers stays there and is loaded from there. SoulWorlds never guesses a folder; it asks the server.
- **What an entry holds:** key, name, environment, generator, seed, whether structures are generated, and the properties of section 6. Seed and generator are only shown; changing them would break the world [P].
- **Known without being created here:** the main world's dimensions (`world.auto-import-default-worlds`) and worlds other plugins or the server's own settings load (`world.auto-import-3rd-party-worlds`), both on as in the original [CF]. Such an entry begins with the defaults.
  - **Worlds that other plugins manage in great numbers stay out of it,** such as one world per plot in SoulPlots: a plugin can say so (17.3), and `world.auto-import-ignore` takes patterns (`plot_*`). **[ours]** Otherwise the list would fill up with thousands of entries.
- **Worlds the server's settings declare** (`[extra-worlds]` in `soulshale.toml`; the first start in a Paper folder puts Multiverse's worlds there) are loaded by the server itself. SoulWorlds takes them over as they are. Deleting or removing one says that the entry in `soulshale.toml` has to go too, because the server would otherwise make the world again, empty, at the next start; it refuses until that has happened.

## 4. Creating, importing, loading, unloading

### 4.1 Create

> **`/worlds create <name> <normal | nether | the_end> [switches]`** · `soulworlds.core.create` · common · any

| Switch | Effect |
|---|---|
| `--seed <seed>` | number or text, as in `server.properties`; random without it |
| `--generator <name[:id]>` | a plugin's generator (4.6) or one of Soulshale's (`void`) |
| `--world-type <normal, flat, amplified, large_biomes>` | only with `normal` [C] |
| `--no-structures` | no villages, temples and so on |
| `--no-adjust-spawn` | the spawn stays where the server puts it (8.1) |
| `--force-spawn-position <x,y,z[:pitch:yaw]>` (`-f`) | the spawn is given, not searched. Also makes creating faster |
| `--generate-bonus-chest` (`-c`) | a chest with things for the beginning near the spawn, as in Vanilla. Not together with `-f`, which leaves out the search it belongs to |
| `--biome @single:<biome>` | one biome everywhere, with the usual terrain or `--world-type flat`, see 4.6 |
| `--generator-settings <json>` | layers and biome of a flat world, in Vanilla's form, with `--world-type flat`, see 4.6 |
| `--properties <a=b,c=d>` | properties (section 6) from the first moment |

- An existing name, loaded or not, is refused **[O2]**, also a folder that already holds something: `import` is the way to that one. **The name of a deleted world is free,** whether that world is kept or not (5.4).
- **The command answers at once.** The world is prepared beside the tick; players go on playing. When it is ready, the sender is told, with the time it took and a click that leads there.
- *Until travel is there (section 7),* the answer has neither that click nor the time.
- In `--properties`, a piece without `=` is a further value of the list before it: `world-blacklist=a,b,pvp=false`.
- Until it is ready, the name is taken and a teleport there waits for it (7.4).
- A server that dies in between makes the world again at the next start or removes the attempt; there is never half a world.
- `world.create-limit-at-once` (1): further ones wait in a queue. **[ours]**

### 4.2 Import

> **`/worlds import <name> <normal | nether | the_end> [--generator <name[:id]>] [--biome …] [--no-adjust-spawn] [--skip-folder-check]`** · `soulworlds.core.import` · common · any

- Takes a world whose folder is there but which has no entry: copied from another server, downloaded, or removed with `remove`. The folder is either at the world's place (section 3) or, as downloads come, `<name>/` in the server's folder.
- **Before it is opened, the folder is looked at beside the tick:** is there a world, of which environment, from which Minecraft version, in which format, with which generator? What was typed and what is there must agree; the original only warns in its documentation that bad things happen otherwise [C]. `--skip-folder-check` skips this.
- A world older than the server can read is refused with the way to upgrade it. If it is in another format than the server's, the server converts it while opening, beside the tick; the world comes once that has ended.
- Player data inside the folder are not used by the server. `/worlds inventories playerdata import` takes them over (14.8).
- A folder copied from this very server has the identity of its original; SoulWorlds gives the copy a new one before it is opened, otherwise the server refuses it.

### 4.3 Load and unload

> **`/worlds load <world> [--skip-folder-check]`** · `soulworlds.core.load` · common · any
>
> **`/worlds unload <world> [--remove-players [destination]] [--no-save]`** · `soulworlds.core.unload` · common · any

- `unload` keeps the entry; the world comes back with `load`, and after a restart if `auto-load` is on [C].
- With players inside it is refused with a hint at `--remove-players` **[O4]**. With it, they go to the destination or to the main world's spawn, **each on their own way without holding up anybody**; the world goes once the last one has left. A player who cannot leave within 10 seconds (loading screen, dead) stops the unloading with their name. **[ours]**
- *Until travel is there (section 7),* `--remove-players` takes no destination: they go to the main world's spawn. The same for `remove`.
- Also refused: the main world, while a backup or pregeneration works in the world, and if a plugin says no. The reason is told.
- `--no-save` drops what has changed since the last save; the answer says how old that one is, or that there is none since the world was loaded. The same for `remove`. The server does not save a world in which nothing has changed, so an old one does not mean that something is lost. **[ours]**

> **`/worlds remove <world> [--remove-players [destination]] [--no-unload-bukkit-world] [--no-save]`** · `soulworlds.core.remove` · common · any

- Unloads and forgets the entry; the folder stays. The last entry is kept for `import`, which offers the old properties again. **[ours]** `--no-unload-bukkit-world` leaves the world loaded; it is also called `--keep-loaded`.

### 4.4 Worlds that load when somebody comes **[ours]**

An idle world costs a little of every tick and some megabytes (18.3). Servers with many worlds that are rarely visited need not pay for them:

| Property | Default | Effect |
|---|---|---|
| `unload-empty-after` | 0 (never, as in the original) | minutes without players, chunks held by plugins or force-loaded chunks after which the world is unloaded, saved |
| `load-on-visit` | `auto` | whether a teleport, a portal, a joining player or one who has died loads the world. `auto`: yes for a world that was unloaded because it was empty, no for one an operator has unloaded; `true` or `false` settle it |

- In the original a teleport into an unloaded world fails **[O4]**; that stays for worlds unloaded by hand.
- **What keeps a world:** players in it or on the way there; somebody who is joining or lies dead and will come back there; a bed or anchor that is asked for; chunks held by plugins or forced; any other work on worlds, and a backup. If chunks keep it, or something refuses the unload, it is tried again after 1 minute, then 2, up to 16, and the console is told once, with who holds them.
- **Never go by themselves:** the main world with its Nether and End, the world the server lets players respawn in, and worlds another plugin has opened: only that plugin can open them again, such as the plot worlds of SoulPlots.
- Whoever visits a world that is just being unloaded because it was empty waits a moment and gets it back. A visitor is told that the world is being opened and waits no longer than `teleport.wait-at-most`. Rights, player limit and price are looked at first: nobody opens a world they may not enter.
- `world.most-loaded` (0, no limit) limits how many worlds are loaded at once besides the main world, its Nether and its End. If the limit is reached, the world empty the longest goes first, whatever its `unload-empty-after`; if none can go, the visit is refused with the reason. A world that was opened or left less than 30 seconds ago stays, so that two visitors do not close each other's world in turn. One with `load-on-visit = false` never makes room, since no visitor would bring it back.
- What an operator loads or creates is loaded above the limit as well; the world empty the longest then goes after those 30 seconds. At the start only as many worlds are loaded as the limit allows, and the console is told how many rest.
- Beings and things never load a world, neither through links nor through portals.
- Clocks of an unloaded world stand still, crops do not grow. The help text of the property says so.

### 4.5 At the start

- Worlds with `auto-load` are loaded at the start, those players left in first. The server is open for players as soon as the main world is there; the others follow beside the tick, and somebody who joins into one of them waits for it (8.3). `world.wait-for-worlds = true` opens the server only when all are there, as in the original.
- **What was unfinished is finished first:** see 5.6.

### 4.6 Generators

> **`/worlds generators [--page] [--filter]`** · `soulworlds.core.generator` · rare · any

- Lists the generators of plugins on this server and Soulshale's own.
- Each one a plugin has registered is there with its plugin and with the ids it offers, and so are those that known worlds have but nobody registers. Java plugins with a generator are there as `bukkit:<Plugin>`, without ids: Bukkit has no way to ask for them.
- Soulshale has a `void` generator built in; the original needs another plugin or a flat world without layers [CR].
- Generators of Java plugins (`Terra`, `VoidGen` …) work where Soulshale's layer for them runs; the name is the plugin's as in the original, `Terra` or `VoidGen:<id>`. A name with nothing in front is looked up among native ones first; the full names are `plugin:<name>[:<id>]` and `bukkit:<Plugin>[:<id>]`.
  - Soulshale tells which plugins have one. A wrong name among those of Java plugins is refused when the world is made, with the server's reason: a plugin may come later than the question.
- **Flat worlds with layers of one's own and worlds of a single biome** are Soulshale's own generators with Vanilla's settings, so every other server can open them too. `--world-type flat --biome @single:<biome>` without layers has the usual ones: bedrock, two of dirt, grass. The settings are kept with the world, `info` shows them, and a regeneration, a clone and an import have them as well. What the server refuses, such as a block or biome it does not know, is answered as it says it.
- Generators with settings for the suggestions, as plugins of the original offer them [WN], come *later*.

## 5. Copying, regenerating, deleting

### 5.1 The common way

All three move folders. **They follow the same four rules:**

1. **The intent is written down first,** then done. A server that dies at any point finishes or undoes it at the next start (5.6).
2. **A folder is copied under another name** and gets its own only when it is complete. Half a copy never looks like a world.
3. **A folder is taken away by renaming,** in one step, not by deleting file by file.
4. **Reading, copying and deleting files happens beside the tick.** Copying takes at most `files.copy-speed` (200 MB per second by default) so that saving the other worlds is not held up.

Before copying, the free space on the disk is compared with the world's size.

### 5.2 Clone

> **`/worlds clone <world> <new name> [--reset-world-config] [--reset-gamerules] [--reset-world-border] [--remove-players]`** · `soulworlds.core.clone` · common · any

- Copies the world with entry, game rules and border [C]. The copy gets an identity of its own; last positions and beds of players, portals and links belong to the original alone.
- **The main world, its Nether and its End** can be cloned like any other. The copy is an ordinary world, which can be unloaded and deleted.
- **A world that is not loaded** is copied beside the tick, whatever its size.
- **A loaded world runs on, and everybody stays in it.** Soulshale hands out its state between two ticks and copies that beside the tick; what is built afterwards is not in the copy. The original writes the whole world and copies it inside one tick **[O1]**.
  - Meanwhile the copied world cannot be unloaded, and no other one without a save: `unload --no-save` waits and says so. While a backup reads the worlds, the copy waits.
  - The server keeps to `files.copy-speed` as well, but copies at least 1 MiB per second, and at once what a save is about to change. A new speed counts from the next copy on. How far it is, is told every 5 seconds, as with a world that is not loaded. A stop of the server ends the copy. 1 GB of the disk has to stay free.
  - `--remove-players` is accepted and not needed; the answer says so.
  - *If a plugin stores the chunks or the players itself,* there is no such state. Then the world is unloaded, copied and loaded again, and the sender is told. With players inside that is refused with a hint at `--remove-players`, which sends them out to the main world's spawn and brings them back to where they were. The main world cannot be cloned there.

### 5.3 Regen

> **`/worlds regen <world> [--seed [seed]] [--reset-world-config] [--reset-gamerules] [--reset-world-border] [--remove-players]`** · `soulworlds.core.regen` · common · any

- Makes the world anew: with the same seed, with a new random one (`--seed` alone) or a given one. Properties, game rules and border stay unless a switch says otherwise [C].
- With `--remove-players` the players inside go to the main world's spawn and come back when the new world is ready [C]. They come back to its spawn; the documentation does not say where **[A]**.
- **The world stays the same one for everybody:** it keeps its identity, and with it beds, last positions, inventories, portals, links, groups, anchors and regions.
- **The old state is kept** (5.4) until the new one runs, and after that as long as a deleted one. If the new one cannot be made, for example because the generator is missing, the old one is put back. If the server died in between and the new one is whole but does not open at the next start, nothing is deleted: the new one stays unloaded, the old one stays kept, and the console says so.
- Where the spawn is: with the same seed the old one stays, checked for safety; with a new seed the server searches one **[A]**.
- The answer names what remains and may surprise: beds that are no longer there, last positions that may lie in rock, portals that lead there, and inventories of players (14.6). It offers the command that empties them. **[ours]**

### 5.4 Delete, bring back, get rid of

> **`/worlds delete <world> [--remove-players] [--now]`** · `soulworlds.core.delete` · common · any

- Works for loaded and unloaded worlds [WN]. The main world cannot be deleted; the original at least asks for it **[O3]**.
- **The world is gone for players at once, but it is kept for 24 hours** in SoulWorlds' folder `deleted/`, then it is deleted beside the tick. `deleted-worlds.keep-for` changes the time, 0 deletes at once as the original does; `--now` does it for one world. The answer says under which number and until when it can be brought back, and how much disk space it takes.
- The world is saved before it goes, with `--now` as well.
- `deleted-worlds.at-most` (20 GB) limits the space, 0 lifts the limit; the oldest goes first. The newest is never removed for it before one hour has passed.
- **A kept world never blocks its name.** Its folder has left the place of the world, and nothing of it is listed under the name any more except by `deleted`. As soon as `delete` has answered, `create`, `clone` and `import` take the same name, without a restart, also for a world of another environment. The new world is another one: section 5.5.

> **`/worlds deleted`** · `soulworlds.core.restore` · common · any **[ours]**

- Lists the kept worlds, newest first: number, former name, environment, whether it was deleted or regenerated and when, until when it stays, size. A click on a line fills in `restore`.
- **Each has a number,** `#1`, `#2` and so on, counted up and never used twice. So several worlds with the same former name can be told apart.

> **`/worlds restore <world | #number> [as <new name> | exchange] [--remove-players]`** · `soulworlds.core.restore` · common · any **[ours]**

- Brings a world back with everything 5.5 lists. It is loaded if it was loaded before.
- **A name** means the kept world that was called so. If there are several, nothing happens; the answer lists them with number, date and size, and a click chooses one.
- **If the name is taken again,** nothing happens at first either. The answer names both ways, each with a click: `as <new name>`, or `exchange`, in which the present world is kept in its place and gets a number of its own. The exchange needs the confirmation of 2.5, and `--remove-players` if somebody is inside. That is also the way back after a `regen`; portals and links then stay with the place, because both states are the same world.
- **If one of its portals has a name that is taken meanwhile,** it gets the name with `-2` behind it.
- **A kept world whose record cannot be read** is listed with its number, never goes by itself, and comes back by number `as <new name>` with default properties.

> **`/worlds purge-deleted <world | #number | *>`** · `soulworlds.core.purgedeleted` · common · any **[ours]**

- Deletes kept worlds for good, at once: one by its number, all of a former name, or all there are. It asks first and names each with number and size. They are gone from the list with the answer; the files follow beside the tick.
- It never touches a world that is not in the list of `deleted`. The word is that of `purge-entities` with what is meant; `purge` alone removed beings in earlier versions of the original.

All three suggest the former names and the numbers.

### 5.5 A new world with an old name

A name can mean several worlds one after another. Everything that belongs to a *world* follows its identity, not its name:

| | After `delete` | A new world with this name | After `restore` |
|---|---|---|---|
| Properties, game rules, border, spawn, time and weather | kept with the world | begins with the defaults | as before |
| Portals in it, its links to other worlds | kept with the world | has none | as before |
| Membership in groups that name it | ends; the group itself stays | belongs to a group only if one of its patterns fits | member again of those groups that still exist |
| Inventories of a world without a group | stay with the players, set aside for this world | everybody begins with nothing | as before |
| Inventories of a group | belong to the group | those of its group, if a pattern makes it a member | untouched |
| Last position in it | set aside | nobody has one. Whoever left the game in the old world joins as if the world were not loaded (8.3) | valid again |
| Bed or respawn anchor in it | set aside; the rules of 8.4 hold | nobody has one | valid again, unless the player has got another one meanwhile |
| Anchors (7.5) in it | stay in the list, marked | do not lead into it; `anchor set` gives the name a new place | work again |
| Texts that **name** it: destinations of portals, `e:` places, `respawn-world`, `join-destination`, blacklists, links that lead to it | stay and lead nowhere | lead into the new world, because they name it. `create` lists them | lead into it |
| Regions, plots, history of edits | each plugin sets them aside for this world, because it was deleted on purpose (22) | none | as before |

- **`regen` changes nothing of this:** the world keeps its identity (5.3).
- **`remove` and `import`** of the same folder keep it as well.
- **`restore … as <new name>`** takes along what belongs to the world; texts that name the old name stay as they are. If another world has its identity now, which is so after `regen`, the one brought back gets an identity of its own and with it nothing that belongs to players.
- What a player has in worlds that are not there is kept for the last 64 of them, beds and places each. Nobody can say of a world that it never comes back: its folder may lie in a backup.
- **Regions and plots go by the name of a world, as in the originals,** as long as nobody says more: a folder that was moved, or a map that is copied afresh, stays protected, and a setting of SoulGuard and SoulPlots lets a new world under an old name begin empty. What SoulWorlds deletes, restores, copies or exchanges leaves nothing to guess, so it holds whatever that setting says.
- Plugins that know nothing of this and store something by the name of the world alone will find it again in the new one. We cannot change that; the events (17.2) tell them enough to do better.

### 5.6 After a crash

| The server died while | At the next start |
|---|---|
| creating | the world is made again with the same seed, or if the generator is missing, the attempt is removed and named |
| cloning | the unfinished copy is deleted; the source was never touched. The console offers the command again |
| regenerating, before the old folder was moved | nothing has happened |
| regenerating, afterwards | the new world is made; if that fails, the old one is put back |
| deleting | the deletion is finished; the folder is in `deleted/` |
| restoring or exchanging | it is finished; each folder is in exactly one of the two places at any time |
| emptying `deleted/` | goes on |

## 6. Properties of a world

> **`/worlds modify [world] <set | add | remove | reset> <property> [value]`** · `soulworlds.core.modify` · common · world
>
> **`/worlds info [world] [--page] [--filter]`** · `soulworlds.core.info` · common · world

`set` for one value, `add` and `remove` for lists, `reset` for the default. A change applies at once and is on the disk within a second. All from [P] unless stated otherwise.

`info` shows what is known about a world (key, id, state, seed, environment, generator) and all its properties, in the order of the original. The spawn joins with travel, since only the thread a world belongs to may read it.

| Property | Values | Default | | What it does |
|---|---|---|---|---|
| `alias` | text with colours | empty | common | the name players see |
| `hidden` | yes/no | no | common | not in lists for players; no prefix in the chat |
| `auto-load` | yes/no | yes | common | loaded at the start |
| `difficulty` | peaceful, easy, normal, hard, 0 to 3 | the server's | common | |
| `gamemode` | the four modes | survival | common | given to everybody who arrives (6.1) |
| `pvp` | yes/no | yes | common | players can hurt each other |
| `allow-flight` | yes/no | **no** **[O13]** | common | outside creative mode (6.1) |
| `hunger` | yes/no | yes | common | the food bar goes down |
| `auto-heal` | yes/no | yes | rare | health comes back by itself in peaceful |
| `allow-weather` | yes/no | yes | common | with no, weather that is there ends and none begins |
| `portal-form` | all, none, nether, end | all | common | which Vanilla portals may be lit or completed; whoever tries is told |
| `player-limit` | number, -1 for none | -1 | common | section 9 |
| `respawn-world` | a world | empty | common | section 8 |
| `bed-respawn`, `anchor-respawn` | yes/no | yes | common | section 8 |
| `adjust-spawn` | yes/no | yes | common | an unsafe spawn is corrected (8.1) |
| `scale` | number above 0 | 1, Nether 8 | common | coordinates through Nether portals (12.3) |
| `world-blacklist` | list of worlds | empty | rare | worlds one cannot go to from here |
| `entryfee-enabled`, `-amount`, `-currency` | yes/no, number, item or `@economy` | no, 0, `@economy` | rare | section 9.3 |
| `allow-advancement-grant` | yes/no | yes | rare | advancements are earned here |
| `keep-spawn-in-memory` | yes/no | yes | – | kept, without effect: Minecraft has had no such chunks since 1.21.9 |
| `unload-empty-after`, `load-on-visit` | 4.4 | 0, `auto` | rare | **[ours]** |
| `view-distance`, `simulation-distance` | 2 to 32 chunks, 0 for the server's | 0 | rare | **[ours]**; the cheapest way to a server with many worlds |
| meta | 6.2 | | rare | |
| spawning | section 10 | | common | |

- `info` shows them in the original's order, in four pages **[O14]**; ours stand at the end.
- A property that is at its default costs nothing: SoulWorlds listens for hunger, healing, weather, portals and advancements only while a loaded world forbids them (18.4).
- `difficulty`, time, weather and game rules belong to one world only if Soulshale keeps them apart. SoulWorlds asks for that, and it is so unless the server's `worlds.separate-values` is `false`. It checks at the start; if it is not so, the console and `/worlds info` say in one line what to set, difficulty and weather are kept for the main world only, and commands that would change all worlds at once ask first. **[ours]**
- `reset difficulty` gives a world the difficulty the main world has at that moment.

### 6.1 Game mode and flight on arrival

- After changing worlds the player gets the world's game mode and the permission to fly or not, `gamemode-and-flight-enforce-delay` ticks later (10) [CF]. With 0 in the same step as the arrival, before anybody can act.
- `soulworlds.bypass.gamemode.<world>` leaves the game mode alone. Operators have it like every permission, so for them no game mode is set [PS].
- `world.enforce-gamemode` and `world.enforce-flight` switch both off for other plugins.
- A change of `gamemode` or `allow-flight` also reaches the players who are in the world already.
- The server ends flight with every new game mode. In a world with `allow-flight` a player gets it back in the next tick, whoever has changed the mode. **[ours]**
- **Inventories come first, then the game mode,** both in the same step if the delay is 0, so nobody carries anything over.
- A flying player who may no longer fly is set down softly: no fall damage for the first landing. **[ours]**

### 6.2 Meta

> **`/worlds meta info [world]`**, **`/worlds meta modify [world] <set <key> <value> | remove <key>>`** · `soulworlds.core.meta.info`, `.modify` · rare · world

Any texts for other plugins, readable as placeholders [M]. Keys have no spaces. At most 100 per world, 1,000 characters each. **[ours: the limits]**

## 7. Destinations and teleports

### 7.1 Destinations

A destination is a text that commands, portals, signs and settings understand alike [D]:

| Form | Where | Example |
|---|---|---|
| `[w:]<world>[:<direction>]` | the world's spawn, perhaps with a direction to look: `n`, `ne`, `east` … | `arena`, `w:arena:se` |
| `a:<anchor>` | a saved place (7.5). A direction behind it is refused **[O12]** | `a:hub` |
| `e:<world>:<x>,<y>,<z>[:<pitch>:<yaw>]` | exactly there; `~` and `~5` count from the player; `e:@here` is replaced by one's place when it is stored | `e:arena:10,64,-3` |
| `pl:<player>` | to a player who is online | `pl:Kim` |
| `ca:<world>:<x>,<y>,<z>:<pitch>:<yaw>:<speed>` | there, and thrown in that direction | |
| `r:<player>`, `r:@self` | bed, anchor or respawn point of a player | |
| `p:<portal>[:<direction>]` | the middle of a portal | `p:exit:n` |
| `ll:<world>` | where one was last in that world (14.5) | `ll:arena` |
| `b:<player>`, `b:playerbed` | old form of `r:`, understood, not suggested | |

- Other plugins can add kinds of their own under their name (17.3).
- The pitch comes before the yaw, as in the original.

### 7.2 Commands

> **`/worlds tp [players] <destination> [--unsafe]`** (`teleport`, `/wtp`) · `soulworlds.teleport.<self | other>.<kind>[.<name>]` · common · any
>
> **`/worlds spawn [players] [--unsafe]`** (`/wspawn`) · `soulworlds.core.spawn.<self | other>[.<world>]` · common · any
>
> **`/worlds check <destination>`** · `soulworlds.core.check` · rare · player: may I go there, and if not, why?

- Players: names with commas, `@a`, `@s`, `@p`, `@r` and every other selector for players, such as `@a[distance=..5]`; one with spaces stands in quotes. The server reads those with conditions, for whom it lets use selectors, and only in a command that is typed. Whoever is hidden from the sender counts as not there. At most `teleport.concurrent-teleport-limit` (50) at once.
- `spawn` leads to the spawn of the world each of them is in. Whoever is teleported by somebody else is told by whom, also if it was the console [C].
- One may send others only where one may go oneself [C].
- `teleport.use-finer-teleport-permissions` (on): the right for the kind **and** the one for the name are needed, `…self.w` and `…self.w.arena`. Off: the first is enough. `soulworlds.teleport.self.w.*` gives all worlds.
- Vehicles and passengers: `teleport.passenger-mode` with the original's seven values [CF]; by default the server decides. Other players in the same vehicle or on the player get off before another world, since nobody has asked whether they may go there.

### 7.3 A safe place

- **Which destinations are made safe:** `w:`, `a:`, `r:`, `p:`, `ll:`, `pl:` and `spawn` **[A]**. `e:` and `ca:` are taken literally: the original puts players exactly there, also into stone, lava and the air, with and without `--unsafe` **[O6]**. *Difference as a setting:* `teleport.check-exact = true` makes `e:` safe as well.
- **Safe is a place** with room for the player's body, with something to stand on or water below, without lava, fire, or a block that hurts, inside the world's border and height. In creative and spectator mode only the room for the body counts **[A]**.
- First the place itself is looked at [WN], then outwards, `safe-location-horizontal-search-radius` and `-vertical-search-radius` (3 each) blocks far. If nothing is found, the player stays and is told; `--unsafe` goes there anyway.
- `r:` leads to where one would come back after a death: beside the bed or the anchor, or to a point that was set. If the bed or anchor is gone, or there is no room beside it, the player stays and is told; `--unsafe` goes there all the same.
- `ca:` throws with at most 10 blocks per tick along each axis.
- `safe-location-horizontal-search-radius` goes up to 16, so that a journey never needs more than nine chunks.
- The search reads chunks that are already there; it never makes the server wait for one (7.4).

### 7.4 What happens on the way

1. Rights, limits and fee are checked (section 9). A refusal comes at once.
2. The chunks at the destination are requested. **The player stays where they are and goes on playing.** If the world is not loaded and may load (4.4), it is loaded first.
3. When they are there, the safe place is looked for in memory and the player goes over in one step.
4. If this takes longer than half a second, a line above the hotbar says so; after `teleport.wait-at-most` (20 seconds) it is given up. **[ours]**
5. A second teleport replaces the first one. Whoever dies or leaves meanwhile does not travel.
6. When the world is about to be unloaded or removed, everybody on the way there turns back at once and is told so. **[ours]**

`teleport.teleport-intercept` (on): the rules of section 9 count for teleports of other plugins, of portals and of Vanilla's `/tp` as well [CF]. Nobody can pay within such a teleport: with a fee it is refused and goes on as a journey of ours to the very same place.

### 7.5 Anchors

> **`/worlds anchor set <name> [location]`**, **`list`**, **`delete <name>`** · `soulworlds.core.anchor.<create | list | delete>` · common · any

Named places with direction; `set` on an existing name moves it [AN]. An anchor in a world that is gone stays in the list, marked, and works again when the world is back; it does not lead into a new world of the same name (5.5).

## 8. Spawn, joining, respawning

### 8.1 Spawn of a world

> **`/worlds setspawn [world:]<x,y,z[,pitch,yaw]>`** · `soulworlds.core.spawn.set` · common · any

- Without a place it is where the player stands and looks. It is the world's real spawn, which Vanilla and other plugins see too.
- `adjust-spawn`: if the spawn is not safe when a world is created or imported, the nearest safe place takes its stead, at most 16 blocks to each side: under the open sky if there is one, for the nearest may be a cave. After `regen` as well. A spawn given with `-f` stays. The console says where it is now, or that there is no safe place. Whoever goes to the spawn meanwhile waits for it, at most `teleport.wait-at-most`. Setting it to an unsafe place on purpose switches the property off for this world [P].

### 8.2 Joining

- `spawn.first-spawn-override` with `first-spawn-location`: new players begin at this destination.
- `spawn.enable-join-destination` with `join-destination`: everybody begins there at every login. `soulworlds.bypass.joinlocation` comes back where they were [PL].
- With both on, new players begin at the first spawn. Who has the permission still goes to the join destination if their world cannot be entered.
- A destination that leads nowhere, or where there is no safe place, is named on the console, and the next rule counts: join destination, then where they were or the main spawn.
- Both off by default. The place is found while the login still runs, so nobody appears somewhere else first.
- Player limit, entry fee and blacklist do not count for joining: nobody has gone anywhere.

### 8.3 Joining into a world that is not loaded **[ours]**

The server puts somebody whose world is missing at the main world's spawn. SoulWorlds:

- loads the world while the login waits, if it may load by a visit (4.4) or is about to be loaded at the start; at most `spawn.wait-on-join` (5 seconds);
- otherwise sends the player to the join destination or the main world's spawn, with the inventory that belongs there (14.4). The place in the missing world is kept as last position.
- does the same if the world they left has been deleted and another one has its name now (5.5), or if they lack the right to be there (9.1). The main world lets everybody in, because there is nowhere else to go;
- lets them appear where they were if their world has only got another name.

### 8.4 Respawning

Which place, in this order [RS] **[O9]**:

1. **Bed or respawn anchor,** if there is one and `bed-respawn` or `anchor-respawn` of the world where the player died allows it. In which world it stands does not matter; section 14 can give each group its own.
2. **World:** `respawn-world` of the world where the player died; else for a Nether or End world its overworld by name (`spawn.default-respawn-in-overworld`); else the same world (`spawn.default-respawn-within-same-world`); else the server decides.
3. **Place:** the spawn of that world (`spawn.enforce-respawn-at-world-spawn`, on), or with the setting off a respawn point of the player if it lies there. Around the spawn players are spread as far as the game rule `respawn_radius` says (`spawn.apply-respawn-radius`), not in adventure mode or without a sky.

- A respawn point set by a command or another plugin counts like a bed.
- A place is looked for when they die, not when they ask to come back: nothing waits then. If none is safe, it is the spawn itself.
- `respawn-world` takes a name or a key, no alias [P]. A world that is not loaded: loaded if it may (4.4) while the player lies dead; if it does not come in time, or may not, a warning on the console and the server decides [RS].
- **Leaving the End through its portal counts as respawning** and follows the same rules, unless links of 12.4 say otherwise. Only "the same world" does not count: nobody would get out.

## 9. Who may go where

### 9.1 Access

- `world.enforce-access` is off by default: everybody may go everywhere [CF]. If it is on, `soulworlds.access.<world>` is needed, for teleports, portals, Vanilla's portals and joining alike.
- `list` shows only worlds one may enter if it is on; those and hidden worlds are shown to whoever may change worlds all the same **[A]**.
- `world-blacklist` of a world names worlds one cannot go to from there.
- Somebody whose right is taken away while inside stays until they leave **[A]**.

### 9.2 Player limit

`player-limit` counts players inside and those on their way. `soulworlds.bypass.playerlimit.<world>` comes in anyway. 0 lets nobody in **[O5]**.

### 9.3 Entry fee

- An amount of an item, or money through Soulshale's economy contract (`@economy`; `@vault-economy` is read as this). `soulworlds.exempt.<world>` pays nothing [FE].
- **It is asked for at the start and taken on arrival,** in the same step in which the player goes over and before inventories change. If nothing comes of the journey, nothing is paid. A player who no longer has the amount by then goes back. Never twice, also through a portal.
- Without a plugin that keeps money, worlds with a fee in money are closed for everybody without exemption, and the console says so at the start.
- Coming back by joining or respawning costs nothing **[A]**.

## 10. Beings: what may spawn, removing them

> **`/worlds entity-spawn-config info [world]`** · `soulworlds.core.entityspawnconfig.info` · common · world
>
> **`/worlds entity-spawn-config modify [world] <kind> <set | add | remove | reset> <property> [value]`** · `soulworlds.core.entityspawnconfig.modify` · common · world

- Kinds: `monster`, `animal`, `water_animal`, `water_ambient`, `water_underground_creature`, `ambient`, `axolotl`, `misc` (armour stands, boats, item frames, dropped items).
- For each kind [P]:

| Property | Default | Effect |
|---|---|---|
| `spawn` | yes | whether they may appear by themselves: naturally, from spawners, eggs, breeding, structures and so on |
| `exceptions` | empty | types for which the opposite of `spawn` holds |
| `tick-rate` | `@unset` | ticks between two rounds of natural spawning; `@bukkit` for the server's default |
| `spawn-limit` | `@unset` | how many of the kind there may be |

- `tick-rate` and `spawn-limit` are handed to the server and cost nothing here. `spawn` with no exceptions is as well for natural spawning. Only exceptions, spawners, eggs and `misc` need a look at each new being.
- Beings that a command or a plugin puts there, that turn into others, come from another world or out of a bucket may always appear.
- `misc` with `spawn` off stops armour stands, boats, minecarts, golems, villagers and the like. Things in motion or without a life of their own (dropped items, experience, arrows, fireworks, lightning, falling blocks, primed TNT and so on) pass. Whoever wants to stop one of them leaves `spawn` on and names it in `exceptions`. **[ours]** Reason: loss of items; nothing would drop any more.
- `misc` has no natural spawning, so `tick-rate` and `spawn-limit` do nothing there.
- `world.apply-entity-spawn-rate` and `world.apply-entity-spawn-limit` leave the two to other plugins.

> **`/worlds purge-entities [world]`** · `soulworlds.core.purge` · rare · world: removes what may not spawn there
>
> **`/worlds purge-all-entities [world] [kinds]`** · `soulworlds.core.purgeall` · rare · world

- They reach loaded chunks only, as in the original. **Spread over ticks**, at most `limits.tick-time` (18.2).
- Players are never removed. Beings with a name, tamed ones, those on a lead and those that carry something (a chest in a minecart, armour on a stand, a dropped item, a trident) are kept unless `--also-named` is given; those with a player on them always are. **[ours]** Reason: loss of data; one mistyped word would cost everybody's pets.
- `world.auto-purge-entities` (off) does the first at every loading. It reaches the chunks that are loaded at that moment.

## 11. Game rules, world border, information

> **`/worlds gamerule list [world]`** · `soulworlds.core.gamerule.list` · common · world
>
> **`/worlds gamerule set <rule> <value> [worlds]`**, **`reset <rule> [worlds]`** · `soulworlds.core.gamerule.set` · common · world

- Several worlds with commas, `*` for all. Rules have Minecraft's present names (`keep_inventory`); old ones (`keepInventory`) are understood. **[ours]**
- They need separate values (section 6).
- Game rules and the border are kept by the server in the world itself, not in `worlds.toml`, so they stay true for whatever else changes them, and go along when the world's folder is moved.

> **`/worlds worldborder <add | set> <size> [time] [world]`**, **`center <x> <z>`**, **`damage <amount | buffer> <n>`**, **`warning <distance | time> <n>`**, **`get`** · `soulworlds.core.worldborder` · common · world

- Times: a bare number is ticks, `10s` seconds, `2d` days of the game [C].

> **`/worlds list [--raw]`** · `soulworlds.core.list.worlds` · common · any
>
> **`/worlds who [world]`**, **`/worlds whoall`** · `soulworlds.core.list.who`, `.who.all` · common · any
>
> **`/worlds coordinates [player]`** · `soulworlds.core.coord` · rare · any
>
> **`/worlds help [command]`**, **`version`**, **`reload`**, **`config <setting> [value]`**, **`debug [0–3]`** · `soulworlds.help`, `soulworlds.core.<version | reload | config | debug>` · common · any

- `list` shows aliases, `--raw` names; unloaded worlds are marked. Players who are vanished for the sender are left out of `who`.
- `debug` alone shows version, worlds and which handlers are awake. With a number it sets `misc.global-debug`: 1 names changed worlds on the console, 2 also the handlers awake, 3 also each writing of `worlds.toml`.
- `/worlds usage` **[ours]**, `soulworlds.core.info`: for each loaded world how long its ticks take, players, loaded chunks, beings and its size on the disk, and what keeps it loaded while nobody is there: `/forceload`, a plugin by its name. The world with the longest ticks comes first, then the one with the most chunks and beings. The size is counted beside the tick, for at most 2 seconds; then it says "at least". It answers "which world makes the server slow", for which people take other tools today.
- **`dumps`** uploads settings and logs to services on the internet in the original. Ours writes a file into the plugin's folder and leaves out secrets and addresses; what is done with it is up to the operator. *Later.*

## 12. Nether and End links

Part `netherportals`. Vanilla's portals in extra worlds lead to the main world's Nether and End without it.

### 12.1 By name

- Without an explicit link a portal follows the names: `arena` ↔ `arena_nether` through Nether portals, `arena` ↔ `arena_the_end` through End portals [NB]. `netherportals.portal-auto-link-when.<nether | end>.<prefix | suffix>` changes the pattern.
- The original has a second pattern for respawning (`world.world-name-format`) that has to be kept the same by hand. Here both read **one** setting; the import takes it over and warns if the two differed.

### 12.2 By command

> **`/worlds netherportals link <nether | end> [from] <to> [--bidirectional]`** · `soulworlds.netherportals.link` · common · world
>
> **`/worlds netherportals unlink <nether | end> [from] [--bidirectional]`** · `soulworlds.netherportals.unlink` · common · world
>
> **`/worlds netherportals list [nether | end]`** · `soulworlds.netherportals.show` · common · any

- One direction only, unless `-b`. An explicit link beats the names. A world linked to itself has this kind of portal switched off [NC].
- `unlink -b` removes the way back only if it points here [NC].
- Links between worlds of any environment are allowed [NB].

### 12.3 Travelling

- Coordinates are multiplied by scale of the source over scale of the target [NB]; an existing portal nearby is used, otherwise one is built, as Vanilla does. `portal.use-custom-portal-search` with `custom-portal-search-radius` (128) changes how far it is looked for. Without it the game's own numbers hold: 16 blocks in a Nether, 128 elsewhere.
- **Unloaded target:** loaded if it may (4.4). While that lasts, the player stands in the portal as during Vanilla's delay. If it may not be loaded, they are refused.
- No target or no right: nothing happens, the player is pushed out of a Nether portal (`bounceback`), and told so once per visit (`send-no-destination-message`, `send-disabled-portal-message`).
- **Whoever an End portal does not take at once is put on safe ground beside it**, at most 16 blocks away: while they wait for the journey or the world, and when they are refused. Below the portals of strongholds there is lava. The same for vehicles with their riders, beings and items, which go back in once the world is open; with `teleport-entities` off only for those with a player on them. **[ours]**
- `teleport-entities` (on): mobs, boats, minecarts and items travel, too. They never load a world. A vehicle with a player on it stays where it is, and the player is told why, if they may not go there or would have to pay: nobody pays for being taken along. **[ours]**
- The rules of section 9 hold, fee included.

### 12.4 The End

- Leaving it through its portal leads to the spawn of the linked world (`handle-end-exit-respawn`, on), or to a bed or anchor if it is in that world or its Nether [RS]. Without a link the rules of 8.4 hold.
- Arriving, the platform of obsidian is built; what it replaces drops as items (`end-platform-drop-blocks`). In the main End the server builds it.
- What is no player comes out at the spawn itself, players at a safe place near it.
- Links to and from the main worlds that say what the server does anyway stay with the server, with its credits after the End.

## 13. Portals

Part `portals`: boxes in the world that do something with those who enter.

### 13.1 Commands

> **`/worlds portals wand`** · `soulworlds.portal.givewand` · common · player: a tool for two corners, left and right click
>
> **`/worlds portals create <name> [destination]`** · `soulworlds.portal.create` · common · player
>
> **`/worlds portals select [portal]`** · `soulworlds.portal.select` · common · player
>
> **`/worlds portals modify [portal] <property> <value>`** · `soulworlds.portal.modify` · common · any
>
> **`/worlds portals info <portal>`**, **`list [filter | world] [page]`**, **`remove <portal>`**, **`config`**, **`debug [on | off]`** · `soulworlds.portal.<command>` · common · any

- **If SoulEdit is there, its selection is used,** the wand then is SoulEdit's [PB]. It is asked for through its placeholder and event; SoulWorlds does not need it.
- `portal-creation.wand-material`: `wooden_pickaxe`, as in the original's settings; its text says wooden axe.
- Without a destination the portal does nothing until it has one; the original's page says so in one place and something else in another (21.1).
- Only those who have asked for the wand since they joined select with it; for everybody else it is an ordinary pickaxe. **[ours]** `select` also selects the portal's box in SoulEdit. Only cuboids can become portals.
- `create` names the volume and asks for a box of more than `portal-creation.ask-above` (100,000) blocks. **[ours]** Names are unique; a portal belongs to one world and is gone with it: a new world of the same name does not take it over (5.5).

### 13.2 Properties

[PC] **[O10]**

| Property | Default | |
|---|---|---|
| `action-type`, `action` (`destination`, `dest`) | `destination` | 13.3. The original's name for the first type, `multiverse-destination`, is read as well |
| `check-destination-safety` | yes | section 7.3 |
| `safe-teleport` (`safe`) | yes | as above; both exist in the original, the difference is not documented **[A]**. Only if both are on, a safe place is looked for |
| `teleport-non-players` | no | needs `teleport-entities` or `teleport-vehicles` as well |
| `price`, `currency` | 0, `@economy` | as the fee of a world (9.3); `soulworlds.portal.exempt.<portal>` |
| `action-success-message` | `@disabled` | text with `{player}` and `{portal}`, `@default`, `@@key` from the language file [PM] |
| `no-permission-message` | `@default` | likewise |
| `owner` | who made it | only shown |
| `location` | the selection | `world:x,y,z:x,y,z` or `@selected-region` |

Another `action-type` empties an `action` that does not fit it, and says so. **[ours]**

### 13.3 What a portal can do

| Type | Parameter | |
|---|---|---|
| `destination` | any destination of 7.1 | common |
| `command` | a command, with `%player%`, `%world%` and placeholders of others; `console:` runs it as the console | rare |
| `server` | name of a server behind a proxy | common on networks |

- **`op:` is not taken over.** It makes the player an operator for the length of a command; a crash or an error in it can leave them one. `console:` does the same job. The import turns `op:` into `console:` only where the command does not depend on the player's place, and names the others.
- A player's command runs with their own rights, in the tick after the step. Names of players in commands are inserted as they are: they consist of letters, digits and `_` only. Placeholders of others are put in as one word without line breaks. **[ours]**

### 13.4 Entering

- A player is in the portal as soon as the feet are in a block of the box, and whoever flies through it within a tick has entered it as well. It works once when entering, not again while standing in it, and not for those who arrive in it by a teleport; `portal-cooldown` (1000 ms) between two journeys.
- `portal-usage.enforce-portal-access` (on): `soulworlds.portal.access.<portal>` is needed, and the rules of section 9 for the world behind it [PP]. Without the right nothing happens but a message **[O10]** (`send-no-permission-messages`).
- **The price** of the portal and the fee of the world behind it are both taken, right before the step; if one cannot be paid, or nothing comes of the journey, nothing is lost.
- **Who has to stay** although nothing is below the portal is put on safe ground beside it, as at an End portal (12.4). **[ours]**
- `teleport-vehicles` (off): a vehicle goes with everybody in it. Everybody needs the right for the portal and the world, and nobody goes if one of them may not. The price is that of who steers; if others on it would have to pay as well, all stay. Off: nothing happens to who rides. **[ours]**
- `teleport-entities` (off): living beings, too, if the portal has `teleport-non-players`; vehicles without players likewise with `teleport-vehicles`. They are looked for four times a second, nobody asks them for rights or money, and they only go to worlds that are loaded. Items and arrows stay. **[ours]**
- **Filling:** water, lava, or the purple blocks of Nether portals; buckets and flint and steel work inside for those with `soulworlds.portal.fill.<portal>` (`bucket-filling`), and an empty bucket takes the filling out again. Buckets stay as they are. It takes the place of air, fluids and fire only, water and lava do not run out, and purple blocks need no frame. While a portal is filled with purple blocks, fences and the like right above, below or beside it keep their shape when the block next to them changes: the server tells only of the change as a whole. `portals-default-to-nether` (off) lets a filled portal without a use behave as Vanilla's. `nether-animation` shows the swaying picture before the journey.
- `frame-materials` (all) limits what the block of the frame may be that is clicked. `clear-on-remove` (off) removes the purple blocks with the portal.
- `use-on-move` exists in the original to save time; here following costs nothing while no loaded world has a portal, so there is no such setting (16.4).
- A portal in a world that is not loaded stays in the list, as in the original [PD].

## 14. Inventories per group of worlds

Part `inventories`. **This is where items could be lost or doubled; 14.7 is the most important section of this document.**

### 14.1 Shares

What belongs to a player is divided into shares [IS]:

| Share | Also | Bundle |
|---|---|---|
| `inventory_contents`, `off_hand`, `armor_contents` (`armor`), `ender_chest` | | `inventory` |
| `hit_points`, `max_hit_points`, `remaining_air`, `maximum_air`, `fall_distance`, `fire_ticks` | the original's further names | `health` (and `air`) |
| `food_level`, `saturation`, `exhaustion` | | `hunger` |
| `xp`, `lvl`, `total_xp` | | `experience` |
| `potion_effects`, `bed_spawn` | | `stats` = health, hunger, experience and effects |
| *optional:* `last_location` | | |
| *optional, later:* `economy`, `recipes`, `advancements`, `game_statistics` | | |

- `all` is everything, optional ones as far as they are switched on. A minus takes one out: `all,-last_location`.
- Optional shares do nothing until **`/worlds inventories toggle <share>`** switches them on.

### 14.2 Groups

- A group is a list of worlds and a list of shares. Worlds may be patterns: `arena_*`, or `r=` with a regular expression [IG].
- **What a group shares is the same in all its worlds. Everything else each world has for itself,** and a world without a group has all for itself.
- After installation there is the group `default` with the main world's three dimensions, sharing `all` [IB]. Every other world has its own inventories from the first moment, which often surprises people; `create` therefore says so in its answer, with a click that adds the new world to a group. **[ours: the hint]**
- A world may be in several groups as long as no share is in two of them. A conflict is refused when a command would make it; the original only reports it. In a file edited by hand the group that comes first by its name has the share; each conflict is named at the start and after a reload, and by **`check-group-conflicts`**.
- **`disabled-shares`** of a group: what its worlds leave alone. Whoever comes there keeps it as it is, and it goes on belonging to where they come from [IG].
- **`groups.toml` counts as a whole.** With a mistake in it the groups from before hold; if it is there at the start already, nobody's inventory changes until it is mended. **[ours]**
- `share-handling.default-ungrouped-worlds` (off) puts all worlds without a group into `default`.
- `share-handling.enable-gamemode-share-handling` (off): each game mode has its own set, in every group.

### 14.3 Commands

> **`/worlds inventories create-group <name> <worlds> <shares>`**, **`delete-group <name>`**, **`add-worlds`**, **`remove-worlds`**, **`add-shares`**, **`remove-shares`**, **`add-disabled-shares`**, **`remove-disabled-shares <name> <list>`** · `soulworlds.inventories.<creategroup | deletegroup | addworlds | …>` · common · any
>
> **`/worlds inventories list`**, **`info <world | group>`**, **`check-group-conflicts`**, **`toggle <share>`**, **`config`**, **`reload`** · `soulworlds.inventories.<list | info | checkgroupconflict | toggle | config | reload>` · common · any
>
> **`/worlds inventories view <player> <world | group> [gamemode] [--ender-chest]`**, **`modify …`** · `soulworlds.inventories.view`, `.view.modify` · common · player: a menu with what the player has there, also offline
>
> **`/worlds inventories give <player> <world | group> [gamemode] <item> [amount]`** · `soulworlds.inventories.give` · rare · any
>
> **`/worlds inventories bulkedit playerprofile clear <players> <worlds and groups> [gamemodes]`**, **`delete <shares> <players> <worlds and groups> [gamemodes]`**, **`clone-world-group <players> <from> <to> [gamemodes]`**, **`clone-player <from> <players> <worlds and groups> [gamemodes]`**, **`bulkedit undo`** · `soulworlds.inventories.bulkedit` · rare · any

- **Changing a group changes what thousands of players carry.** The original warns of it in its documentation; ours says after each change in one line which worlds share what now, and:
  - **a new group is empty,** as in the original. If its worlds already have players' things, the answer says so and offers the command that takes over the sets of one of them [IG];
  - **a world that leaves a group** begins with a copy of what each player had in the group, as in the original (`always-write-world-profile`). This is noted once and done for each player at their next visit, instead of storing everything twice all the time;
  - **a deleted group** asks first and leaves its sets where they are; making a group of the same name brings them back. **[ours]**
  - whoever is in one of these worlds has at once what belongs there now, everybody else when they next come there. Groups and settings changed in the files and read with `reload` leave copies as well; what players wear follows at their next change of world.
- `bulkedit` for everybody (`@all`) is also noted and done player by player, so it is finished at once however many players there are. It asks first, names the number of players, and can be taken back for 24 hours with `bulkedit undo`. **[ours]**
- **Worlds and groups** of `bulkedit` are `@all`, or `world=a,b;group=x,y`. With `--include-groups-worlds` (`-i`) those worlds count as well that are in the groups named. `clone-world-group` copies from one place to one or more. Players are names with commas between them, at most 100, or `@all`. Game modes can be named only while each has sets of its own.
- **Named players are changed at once, also those who are away,** beside the tick, ten at a time; whoever asked is told how far it is every five seconds, and at the end. If the server stops in between, it goes on at the next start.
- **Undo** puts back what was there before the change; items a player has got since then stay beside it. It counts for the last change that was not taken back, with a question that says how long ago that was. The next one takes back the one before.
- `give` puts items into a set whether the player is using it or not; what does not fit is told, not dropped. The item is an id, or SNBT such as `{id:"minecraft:stone",components:{…}}`; the server offers plugins no reader for `stone[…]` **[Soulshale]**.
- **`modify` while its owner plays:** the menu only shows. Each click is an order to take exactly the item that was seen there, or to put one in; if something else lies there by now, nothing happens and the editor is told **[ours]**. So two editors, or an editor and the player, never overwrite each other. An item put on another one of its kind joins it; it never takes the place of a different one. For a player who is away it may take up to half a minute until an item has arrived; it is seen in the menu all the while.
- Whoever is dead cannot be changed until they are back.
- The original's menu without arguments (`group`) and the commands for its cache are not needed (section 20).

### 14.4 When things change over

- **At the change of world,** in the same step in which the player arrives, before anything else can happen to them.
- **At a change of game mode,** if game modes have their own sets.
- **On joining,** if the world somebody joins into has another set than the one they carry: the group was changed, the world is gone, or somebody moved them. The original keeps the last world of each player for this [IE].
- **On respawning in another world:** what death leaves is done first, then the change.
- Whoever has `soulworlds.inventories.bypass.world.<world>` or `.group.<group>` keeps everything. It counts only with `share-handling.enable-bypass-permissions` (off), because operators have all permissions.
- Only shares that differ between the two worlds are touched. Between worlds of one group nothing happens at all.
- An open menu is closed before; what lies in a workbench goes back into the inventory. What is on the pointer and in the own crafting grid goes there as well. What finds no room stays with the set that is put away and comes back with it as soon as there is some. Nothing is dropped.
- **Beds:** with `bed_spawn` the respawn point belongs to the group, or to the world without one. After dying, that of the world one has died in counts.

### 14.5 Last location

Off by default. When it is on [IL]:

- Going to a world or group with a last location leads there instead of to the destination asked for, whatever that was **[O11]**. A group has one place for all its worlds.
- `apply-last-location-for-all-teleports = false`: only `ll:<world>` does it. `use-optionals-for-ungrouped-worlds = false`: only for groups. `add-disabled-shares <group> last_location`: not for this one, for example a lobby. `reset-last-location-on-death`: death forgets the place.
- The original teleports twice, first to the destination, then to the last place, which confuses `/back` of other plugins. Ours finds the place before the journey and goes once.
- Each player has one last place for a world or group, whatever their game mode. `ll:<world>` without one leads to the spawn. Coming back after death and leaving the End are no journeys: they go where the game sends one.

### 14.6 Worlds that are made anew

What a world without a group has for itself belongs to its identity, so a new world with an old name begins empty (5.5). `regen` and `delete` do not touch what players carry in the group; the original does not either and its documentation gives a command for it [IE]. Our answer to `regen` offers `bulkedit playerprofile clear @all world=<name>` with a click.

### 14.7 Nothing is lost, nothing is doubled

1. **What a player does not carry at the moment is stored with the player,** in the same record of the server as the inventory they carry, not in files of our own. Both are written in one go. A crash can only bring back an earlier state of the whole, in which everything is there once.
2. **Which set the player carries is stored with it.** After a crash, an update or a change of settings it is never guessed from the world they stand in.
3. **The change is one step** without another player, plugin or tick in between.
4. **A set that cannot be read is kept as it is** and named on the console; the player gets an empty one in its place, may not lose the old one by playing on, and an admin can repair it.
5. **Items are kept in the game's own format** with its version and brought up to date by the server, so shulker boxes, books and items of plugins survive updates. The original recommends its users the same and has it switched off by default [IF].
6. **Chests and players fit together:** the server writes players and chunks that exchanged something in one go. With files of our own, a crash between two files could double what was just put into a chest.
7. **Unused sets are compact.** One with 41 full slots takes some kilobytes; empty ones take nothing. They are only in memory for players who are online.

### 14.8 Player data of worlds from elsewhere

> **`/worlds inventories playerdata import <world> [folder]`** · `soulworlds.inventories.importplayerdata` · rare · any

Takes over the players from the folder of a world copied from another server into the set of this world and its group [II]. In the original this needs a plugin of its own that brings fewer values; ours takes everything the server's own format has. Existing sets are not replaced unless `--replace`, and one a player carries at the moment never is. Without a folder it is the one of the world. The files are named by UUID; whoever the server has never seen is named and left out.

## 15. Sign portals

Part `signs`, *later*.

- **Sign:** `[mv]` on the second line, a destination on the third [SG]. A right click travels. Ours is `[world]`; `signs.words` accepts others, and with the import `[mv]` is added, because thousands of signs stand on existing maps and nobody can change them all. The word on a sign is not a command.
- **Portal style:** a sign next to a Nether portal makes the portal lead to the destination [SP].
- **Redstone:** `[A:5:UP]` on the first line sends animals (`A`), monsters (`M`), players (`P`) or `ALL` within that distance when the sign is powered [SR].
- `soulworlds.signportal.create`, `.use`, `.validate`. A valid sign turns green, an invalid one red.

## 16. Settings, storage, moving over from Multiverse

### 16.1 Files

| File | Holds |
|---|---|
| `config.toml` | everything for the whole server, with a section for each part |
| `worlds.toml` | the worlds with their properties |
| `anchors.toml`, `portals.toml`, `links.toml`, `groups.toml` | what their names say |
| `deleted/` | kept worlds until they expire (5.4), each in a folder with its number, with everything needed to bring it back. If the worlds are on another disk than the plugin's folder, this one and `work/` lie in `<level-name>/soulworlds/` |
| `work/` | what is unfinished: intents and copies (5.6) |
| `import/` | what an import still has to do, until it is over (16.5) |
| `import-report.txt` | what the last import has taken over and what not |
| `lang/<language>.json` | texts |

- TOML instead of the original's YAML, as in our other plugins; names and defaults are the original's.
- Files are written beside the tick, first complete under another name, then put in place. The last five versions are kept.
- A file edited by hand keeps its comments and order. It counts after `/worlds reload`, which names what has changed.
- What a player has in other groups is in the server's player data (14.7).

### 16.2 The parts

`parts.portals`, `parts.netherportals`, `parts.inventories` (and later `parts.signs`): `true` or `false`. It is one plugin with all parts in it.

- **A part that is off** has no commands, no handlers, no files, and costs nothing.
- `portals` and `netherportals` are on from the start; both do nothing noticeable until there is a portal or a second Nether.
- **`inventories` is on as well,** as for most servers with the original. Whoever wants one inventory for all worlds switches it off, or adds the worlds to the group. It is the part that changes something at once, therefore the first start names it on the console, and it comes into effect only for worlds outside the main one.
- **Switching `inventories` off later** loses nothing: everybody keeps what they carry, the other sets stay stored. Switching it on again goes on from there.

### 16.3 Settings of the original, taken over

Section and name are the original's [CF] [PF] [NF] [IF]; sections of the add-ons stand below the name of the part.

| Section | Names, default in brackets |
|---|---|
| `world` | `auto-import-default-worlds` (yes), `auto-import-3rd-party-worlds` (yes), `enforce-access` (no), `enforce-gamemode` (yes), `enforce-flight` (yes), `gamemode-and-flight-enforce-delay` (10), `apply-entity-spawn-rate` (yes), `apply-entity-spawn-limit` (yes), `auto-purge-entities` (no) |
| `teleport` | `use-finer-teleport-permissions` (yes), `passenger-mode` (`default`), `concurrent-teleport-limit` (50), `teleport-intercept` (yes), `safe-location-horizontal-search-radius` (3), `safe-location-vertical-search-radius` (3) |
| `spawn` | `first-spawn-override` (no), `first-spawn-location`, `enable-join-destination` (no), `join-destination`, `default-respawn-in-overworld` (yes), `default-respawn-within-same-world` (yes), `enforce-respawn-at-world-spawn` (yes), `apply-respawn-radius` (yes) |
| `portal` | `use-custom-portal-search` (no), `custom-portal-search-radius` (128) |
| `messaging` | `enable-chat-prefix` (no), `chat-prefix-format` (`[%world%]%chat%`), `register-papi-hook` (yes; here `api.placeholders`), `invalid-papi-format-returns-blank` (yes), `default-locale` (`en`), `per-player-locale` (yes) |
| `command` | `resolve-alias-name` (yes), `simplified-destination-tab-completion` (no), `confirm-mode` (`enable`), `use-confirm-otp` (yes), `confirm-timeout` (30) |
| `misc` | `global-debug` (0), `debug-permissions` (no) |
| `portals` | `portal-creation`: `wand-material`, `bucket-filling` (yes), `frame-materials` (all), `clear-on-remove` (no); `portal-usage`: `enforce-portal-access` (yes), `send-no-permission-messages` (yes), `portal-cooldown` (1000), `portals-default-to-nether` (no), `nether-animation` (yes), `teleport-vehicles` (no), `teleport-entities` (no) |
| `netherportals` | `portal-auto-link-when` (`_nether`, `_the_end`), `handle-end-exit-respawn` (yes), `bounceback` (yes), `teleport-entities` (yes), `send-disabled-portal-message` (yes), `send-no-destination-message` (yes), `end-platform-drop-blocks` (yes) |
| `inventories` | `share-handling`: `enable-bypass-permissions` (no), `enable-gamemode-share-handling` (no), `default-ungrouped-worlds` (no), `use-optionals-for-ungrouped-worlds` (yes), `active-optional-shares` (none); `sharables`: `reset-last-location-on-death` (no), `apply-last-location-for-all-teleports` (yes) |

**Ours besides:** `commands.short-names` (yes), `.extra-names` (none); `world.create-limit-at-once` (1), `.auto-import-ignore` (none), `.wait-for-worlds` (no), `.most-loaded` (0), and the defaults of `unload-empty-after` (0) and `load-on-visit` (`auto`); `teleport.check-exact` (no), `.wait-at-most` (20 s); `spawn.wait-on-join` (5 s); `deleted-worlds.keep-for` (24 h), `.at-most` (20 GB); `files.copy-speed` (200 MB/s); `limits.tick-time` (2 ms); `portals.portal-creation.ask-above` (100,000); `colors`; `parts`.

### 16.4 Not taken over

| Names | Reason |
|---|---|
| `world.warn-alias-conflicts` | conflicts are always named |
| `world.world-name-format` | the same as `portal-auto-link-when` (12.1) |
| `event-priority.*` | meant for conflicts between Java plugins; comes if somebody needs it |
| `misc.bukkit-yml-path`, `server-properties-path`, `paper-global-config-path`, `auto-detect-generator-plugins`, `silent-start` | Paper's files; nothing to detect |
| `misc.show-donation-message` | we ask for none |
| `command.show-legacy-aliases`, `messaging.warn-invalid-papi-format` | no such names here; wrong placeholders are named with `debug` |
| `portal-usage.use-on-move` | 13.4 |
| `sharables.use-byte-serialization-for-inventory-data`, `use-improved-respawn-location-detection`; `performance.*` | one format, one store, no cache to tune (14.7) |

The import names each of these if its value differs from the default.

### 16.5 Moving over

> **`/worlds migrate multiverse [folder] [--dry-run]`** · `soulworlds.core.migrate` · common · any

- `--dry-run` shows what would happen and changes nothing. The original's folders are never changed. What was made here already is not replaced; it is named.
- The import refuses while the original itself runs on the same server (Soulshale can run it as a Java plugin): two managers for the same worlds would undo each other's work. SoulWorlds then does nothing but say so.
- **Versions:** the files of version 5; those of version 4 are first brought up to date by the original itself. It says so if it finds them.

| From **[O13]** | To | Notes |
|---|---|---|
| `Multiverse-Core/worlds.yml` | `worlds.toml` | one entry per key such as `minecraft:arena`. All properties of section 6; `spawning`, `meta`, `entry-fee`; the spawn. `@vault-economy` becomes `@economy`. Folder, seed and generator are compared with the world on the disk; the disk wins and the difference is named |
| `Multiverse-Core/anchors.yml` | `anchors.toml` | `world:x,y,z:pitch:yaw` |
| `Multiverse-Core/config.yml` | `config.toml` | 16.3, 16.4 |
| `Multiverse-Portals/portals.yml`, `config.yml` | `portals.toml`, `config.toml` | the action, box, price, messages, owner |
| `Multiverse-NetherPortals/links.yml`, `config.yml` | `links.toml`, `config.toml` | |
| `Multiverse-Inventories/groups.yml`, `config.yml` | `groups.toml`, `config.toml` | |
| `Multiverse-Inventories/worlds/…`, `groups/…`, `players/…` | the player data | one file per player and world or group, by name of the player; `playernames.json` and `players/<uuid>.json` tell who that is |
| Permissions | a table in the documentation | `multiverse.` becomes `soulworlds.`, `mv.bypass.` and `mvinv.bypass.` become `soulworlds.bypass.` and `soulworlds.inventories.bypass.` |
| Commands in signs, menus, command blocks | listed as far as they stand in portals | the rule of 2.1; `commands.extra-names` helps in between |

**Inventories need the most care:**

- They come over **beside the tick, player by player**; somebody who joins before their turn is done first, while the login waits. A server with 50,000 players can be used at once.
- **The live inventory stays** what the server has. The files count only for sets that are not in use. Which set is in use says the last world of the player.
- Items are written there in one of two forms (a description of the item, or bytes of the game's own format) and with the version they were stored with; the server brings them up to date.
- A file that cannot be read, or a name that belongs to nobody we know, is left out and named. Nothing is guessed.
- **The import can be repeated.** Whoever has not played here since gets what the files have now; whoever has keeps what they have and is named. Every player who came over is noted with it, so nobody gets anything twice.
- **Changes for many players (14.3) that somebody has not had yet** are done before their sets come: they mean what was there until then.
- **After a stop or a crash in the middle** the next start goes on by itself.
- A report has: worlds, portals, groups; for five players the number of items per set before and after; all that was left out.

**What Soulshale does itself:** its first start in a Paper folder reads the worlds from the original's list and declares them in its own settings (section 3). The import takes them into `worlds.toml` and names the entries that may be removed from `soulshale.toml`.

## 17. What SoulWorlds offers other plugins

### 17.1 Placeholders

`%soulworlds_<name>[_<world>]%`, without a world for the one the player is in [PH]: `alias`, `animalspawn`, `autoheal`, `blacklist`, `currency`, `difficulty`, `entryfee`, `environment`, `flight`, `gamemode`, `generators`, `hunger`, `isloaded`, `key`, `meta_<key>`, `monstersspawn`, `name`, `playercount`, `playerlimit`, `price`, `pvp`, `seed`, `time`, `time_12h`, `time_24h`, `time_<format>`, `type`, `weather`. Of groups [IH]: `world_groups`, `group_name`, `group_worlds`, `group_shares`, `group_players`, `group_playercount`.

- The original's begin with `multiverse-core_` and `multiverse-inventories_`. They are answered as well while no other plugin does, so that scoreboards go on working.
- A name with an underscore is read as the longest world that fits; quotes as in the original work, too.
- `difficulty` is the property of the world, not what somebody has set since with the game's own command.
- What nobody knows, such as a world that does not exist, stays as it was typed. `api.placeholders` switches all of them off.

### 17.2 Events

Before (may be refused) and after: creating, importing, loading, unloading, cloning, regenerating, removing, deleting, restoring and exchanging a world, and when a kept one is gone for good; a property that changes; a teleport to a destination; a portal that is used. Only after: a change of inventories, for whoever is in a world must have what belongs there; a plugin refuses the journey instead. What nobody listens to costs nothing. `docs/api.md` describes all of them.

- **A refusal is told with its reason** and the name of the plugin: "arena does not allow it: A match is on." Without a reason it says so, too. Nothing has changed then.
- **Silence is consent.** For work on a world the question is asked beside the tick and waits five seconds at most. If a plugin has not come back by then, the work begins and the console says so. The other way round one broken plugin could keep an operator from every world. Journeys, portals and properties are asked where they happen, as any event of the server.
- **Asked and told is what somebody wants:** a command, and later a plugin's order. What SoulWorlds does by itself is not: loading at the start, worlds that come and go with their players (4.4), kept worlds whose time is over, and work that a crash has cut off. That one was asked about before, and its end is told.
- **What has happened tells which world is meant** by name, key and identity, and tells apart: a copy with an identity of its own; new ground under the old identity; deleted, with the number under which the world is kept, or for good; back, perhaps under another name; and one world in the place of another, or the same one in an earlier state. So another plugin knows whether its data go, stay, move or are copied.
- After a crash the same can be told twice, and a new world can be open for some ticks before it is told.

### 17.3 Functions

After the rules all our plugins share: list and data of worlds, properties, create, load, unload, clone, regenerate, delete (as an order that reports its end), destinations read and travelled to, portals and links, groups and what a player has in one. **Extensions:** kinds of destinations, actions of portals, shares, suggestions for generators.

- **There are by now:** worlds with their properties, changes to them, and work on worlds with the kept ones. A change carries the version of the value it goes out from; another value by then is a conflict, never written over. It is called saved only once it is on the disk. The end of work is known after a crash as well. The others come when a plugin needs them.
- **Pages for a panel, a draft:** worlds, deleted worlds, portals, inventory groups, settings. They run the commands themselves for the person in the browser, so permissions, checks and questions are the same. Game rules and spawn are buttons and no fields, since the server keeps them and only for loaded worlds. The size of a world is not a column: it would mean reading its folder.
- **Claiming worlds:** a plugin says "I manage the worlds `plot_*`". SoulWorlds then does not take them in, load, list, unload or delete them, and gives them the inventories of the group the plugin names. The main world, its Nether and its End nobody can claim. SoulPlots needs this for plots that are worlds of their own.

**Java plugins that build on Multiverse** do not find it with SoulWorlds. Imitating its Java interface would be a project of its own. Such servers can go on running the original on Soulshale.

## 18. Nothing holds up the tick

### 18.1 Operations

"In the tick" is what has to run there because it changes what the server's threads share. The goal is SoulWorlds and the server together. "Today" is what Soulshale's development version of 2026-12-25 does, released as beta.40; read in its code and documentation. Creating, loading and unloading were measured on that day; the figures are in section 16 of the architecture plan.

| Operation | Beside the tick | In the tick | Goal per tick | Soulshale today |
|---|---|---|---|---|
| **Create** | search of the spawn, first chunks, files | registering the world | 2 ms | preparing runs on threads of its own; the longest tick is about 1 ms longer than without it |
| **Import, load** | look at the folder, read spawn and settings | registering | 2 ms | 1.5 ms. The server converts formats beside the tick |
| **Unload** | writing the chunks | taking the world out | 5 ms | 1.4 to 2.8 ms; the world is written while the ticks go on, also on a slow disk |
| **Clone** | copying | hand-out of a consistent state | 2 ms | the server saves all worlds together between two ticks and copies beside them (after beta.40) |
| **Regenerate** | the same as unload and create | renaming the folder; registering | as these | |
| **Delete, restore** | deleting files, hours later | renaming the folder; unload and load | as these | deleting for good is a call of the server; keeping and restoring a plugin does with the files itself. The name is free at once (5.4) |
| **Back up one world** | copying | consistent state | 2 ms | as clone: the copy of a loaded world |
| **Safe place** | loading the chunks | looking at up to 343 places in memory | 0.1 ms per player | chunks can be requested without waiting |
| **Teleport** | loading world and chunks | the step from world to world | 0.2 ms per player | the player stays in the old world until the new place is ready |
| **Change of inventories** | reading player data at the login | exchanging the sets in memory | 0.1 ms per player | slots are written in one call; player data are saved by the writer's thread |
| **Properties, portals, groups** | writing files | changing them in memory | 0.05 ms | |
| **Purging, counting** | sizes on the disk | beings, spread over ticks | 2 ms | |
| **Import of 50,000 players** | all of it | – | – | player data can be read and written on any thread |

### 18.2 Rules

- **No call that waits runs inside a tick:** none for a chunk, a file, a lock another thread holds for long, or the internet. This is checked by a lint and a review list, as in our other plugins.
- What has to run in the tick and is many things (beings, players) has a budget: `limits.tick-time`, 2 ms for all of SoulWorlds together; the rest goes on in the next tick.
- One heavy operation at a time (create, clone, regenerate, delete); others queue and say so. Loading and unloading may run beside it.
- `/worlds usage` shows the longest time SoulWorlds has needed in one tick since the start, and for what.

### 18.3 Idle worlds and many worlds

- Measured on beta.38: a world in which nothing happens costs 16 to 26 µs of every tick and 2 MB; 300 of them 7.9 ms. From beta.40 on, one without players, loaded chunks and waiting work does a whole tick only every 20 ticks.
- What SoulWorlds adds to an idle world: **nothing per tick,** and less than 1 KB.
- **1,000 known worlds of which 20 are loaded cost as much as 20,** with `unload-empty-after`. The timer looks at a world when its last player leaves, not regularly. Measured in 16.10 of the architecture.
- Soulshale can hold at most 1,024 worlds loaded at the same time, the main world's dimensions included. One more is refused with the reason.

### 18.4 What rests while nobody needs it

| Handler | Awake while |
|---|---|
| movement of players | a loaded world has a portal |
| new beings | a loaded world has exceptions, or forbids a kind |
| hunger, healing, fighting, weather, lighting of portals, advancements | a loaded world forbids it |
| changes of the game mode | a loaded world has `allow-flight` |
| damage of a fall | somebody has lost their flight in the air and has not landed yet |
| Nether and End portals | the part is on and there is an extra world |
| change of world, respawn, teleport | always; one look into a table |
| blocks (buckets, fire) | a loaded world has a portal that may be filled |

## 19. Goals

### 19.1 What the original needs

Seen on 2026-12-24 (Paper 26.1.2, two processor cores, no players or one), as the time in which the server answered nothing else **[O1]**. A tick has 50 ms.

| Operation | Original | Goal, longest single tick |
|---|---|---|
| create a normal world | 4.6 to 5.3 s | 2 ms |
| create a Nether, End, flat world | 0.8 s, 0.2 s, 0.1 to 0.3 s | 2 ms |
| clone a world of 256 chunks | 1.0 s | 2 ms |
| unload it | 1.0 s | 5 ms |
| load it | 0.5 s | 2 ms |
| regenerate it | **11.5 s** | 5 ms |
| delete a small world | 0.05 s | 1 ms |

Whether the goals can be met depends partly on Soulshale (18.1). They count for SoulWorlds' own part in any case. On 2026-12-25 it allows those for creating, loading and unloading, and T2 (section 16.3 of the architecture plan).

### 19.2 Targets

| Goal | Value | Reason |
|---|---|---|
| **T1** One world besides the main one, nobody does anything | below 0.01 ms per tick for SoulWorlds, below 2 MB | |
| **T2** A normal world, from the command to the arrival | below 10 s, no tick above 50 ms because of it | |
| **T3** Clone a world of 5 GB that is not loaded | below 60 s, no effect on ticks | 200 MB/s |
| **T4** Delete a world of 50 GB | gone for players in below 100 ms, no tick above 50 ms while it is deleted later | |
| **T5** Teleport into a loaded world whose chunks are there | in the next two ticks | |
| **T6** Teleport into a world that has to be loaded | below 2 s | players wait that long without asking |
| **T7** Change of inventories, 41 full slots both ways | below 0.1 ms | 100 players in one tick, from a lobby for example: 10 ms |
| **T8** 500 players moving in worlds with 1,000 portals | below 0.05 ms per tick | one look into a table by chunk |
| **T9** 1,000 known, 20 loaded worlds | below 5 MB for SoulWorlds, start below 1 s longer than with 20 | |
| **T10** 50,000 imported players with four sets each | below 10 minutes, no tick above 50 ms | |
| **T11** Stored size of a set with 41 ordinary items | below 4 KB | |
| **T12** Killing the server at any point of 5.6 and 14.4, a thousand times | nothing lost, nothing doubled | the test decides about the release |

## 20. Differences from the original

| Difference | Reason |
|---|---|
| Messages have the look of our plugins, not the colours of the original (2.6) | one look for all plugins |
| Names of the main commands and permissions | our own name; the rest of each command is the same (2.1) |
| One plugin with parts instead of five | one command, one help, one start; nothing to keep in step. A part that is off costs nothing |
| Creating, copying, regenerating and deleting answer at once and work beside the tick | speed, the reason for this plugin |
| The server opens before all extra worlds are loaded | speed; a setting brings the other back |
| Deleted and regenerated worlds are kept for 24 hours; `deleted`, `restore`, `purge-deleted` | loss of data; a setting switches it off |
| A new world with the name of a deleted one takes over nothing of it: no portals, groups, inventories, beds, last positions, anchors | loss of data: otherwise what belongs to the kept world would be overwritten, and players would appear in the rock of the new one |
| Unfinished work is finished or undone after a crash | loss of data |
| The main world cannot be deleted | loss of data |
| Where a plugin stores the chunks or the players itself, `clone` unloads a loaded world, refuses one with players inside and cannot copy the main world | such a server has no consistent state to copy from |
| `import` checks environment, version, format and generator | loss of data: the original's own documentation warns of it |
| What players have in other groups is in the server's player data | loss of items: only so are inventory and chests saved in one go |
| Inventories need no cache and no settings for it | follows from it |
| The set a player carries is stored with them | loss of items |
| Files of players' names are not needed | the server's ids are used; a new name loses nothing |
| Bulk changes for everybody are noted and done player by player, and can be undone for 24 hours | speed; loss of data |
| `delete-group` asks first, and the sets of a deleted group stay | loss of items |
| `modify` takes and puts single items instead of writing the whole menu back when it is closed | loss and doubling of items: the player may go on playing, and two may edit at a time |
| Of two groups that share the same, the first by name has it, and each conflict is named | the documentation only says that it must not be; so it is the same after each start |
| With a mistake in `groups.toml` no group changes, and nobody's inventory | loss of items: without one group its players would get the sets of single worlds |
| What has no room when a set is put away stays with it instead of being dropped | loss of items |
| Where a group is entered is `respawn-world` and the spawn of a world, not a setting of the group | one place for it instead of two |
| One last location for all game modes | a game mode changes what one carries, not where one was |
| A world leaves the groups that name it when it is deleted, and is back in them when it is restored | otherwise the next world of that name would share what a group carries |
| `last_location` travels once, not twice | clearly better; `/back` of others works |
| The fee is taken on arrival | loss of items: nobody pays for a journey that does not happen |
| Other players in a vehicle that comes along get off before another world | otherwise they would get past access, limit and fee |
| `ca:` is not faster than 10 blocks per tick along each axis | Soulshale, as the game |
| The horizontal search radius ends at 16 | speed: more would load dozens of chunks for one journey |
| `teleport.wait-at-most` | addition: a journey that hangs ends some time |
| Portals' `op:` is not taken over | safety: a crash could leave operators behind |
| The box for a portal is selected only by those who have asked for the wand | otherwise every wooden pickaxe would stop working for operators |
| All on a vehicle need the rights for a portal, and none of the others may have to pay | otherwise it would be a way around access and price |
| Whoever a portal does not take is put beside it if they would fall | loss of items |
| Another `action-type` empties an action that does not fit | a place is no command; it would only fail when somebody enters |
| `purge` spares beings with a name, tamed ones, and those that carry something of a player | loss of data; a switch includes them |
| Joining into a world that is not loaded | loss of items: the server would put players at the same place of another world, perhaps into rock |
| Joining without the right to be in the world one left leads to the main spawn, also after a world was made anew | otherwise the right would only hold for those who come from elsewhere |
| Whoever leaves an End that belongs to no world is not put back into it | otherwise nobody would get out |
| `unload-empty-after`, `load-on-visit`, `view-distance`, `simulation-distance`, `usage` | additions, off or without effect by default |
| One setting for the names of Nether and End | two that must agree would be a trap |
| A changed language file counts after `reload` | nothing speaks for a restart |
| Worlds of other plugins can be left out | addition; needed for plots with worlds of their own |
| Settings in TOML | as in our other plugins; mistakes are found with their line, comments stay |
| `dumps` uploads nothing | privacy |
| No `group` menu in the chat, no `cache` commands, no `bulkedit globalprofile`, `migrate` | `create-group` and its relatives do the first; there is no cache, no global profile and one format |
| `spawn-limit` and `tick-rate` of `misc` do nothing | the game has no natural spawning for it |
| `spawn` off for `misc` lets dropped items, arrows and the like pass | loss of items |
| Beings of commands, plugins and buckets, and those that change their kind or world, may always appear | somebody wants them, or they were there before; refusing them would lose them |
| A vehicle does not take a player through a portal who would have to pay | the fee can only be taken from somebody who goes themselves; otherwise it would be a way around it |
| `portal-form` holds for portals that players or fire make, not for the one the game builds for a traveller on the other side | otherwise there would be no way back |
| The first landing after losing flight does not hurt | a change by an operator should kill nobody |
| Flight comes back after a new game mode in a world with `allow-flight` | the world's rule would otherwise end with the next `/gamemode` |

## 21. Where the public documentation is silent or contradicts itself

### 21.1 Contradictions, and what we take

| Topic | Sources | We take |
|---|---|---|
| Default of `allow-flight` | properties: true; written file: false | false, observed **[O13]** |
| Spaces in names of worlds | commands page: impossible in one paragraph, with quotes in another | impossible, observed **[O2]** |
| Switch for the spawn | `--adjust-spawn` and `--no-adjust-spawn` on one page | `--no-adjust-spawn` |
| Seed when regenerating | text: the same; switch: random without a value | both: without the switch the same, with a bare switch random |
| `gamerule` | page: one world at the end; in the game: several or `*` | several |
| Names of game rules | page: `doDaylightCycle`; in the game: `keep_inventory` and so on | the new, the old are understood |
| Tool for portals | text: wooden axe; settings: wooden pickaxe | the pickaxe |
| Portal without a destination | one place: leads to where one stood; another: has none until set | none |
| Destination `e:` and `--unsafe` | page: the switch is needed for unsafe places; seen: `e:` goes anywhere | what was seen **[O6]** |
| Command for conflicts | page: `check-group-conflict`; in the game with an s | with an s; the other is understood |
| Several groups with the same world | how the original picks one if two share the same is not told; only that it is a mistake | a world may be in several, each share only in one of them |
| Bypass permissions for operators | said to be off by default, and to come with operator | operators have them |
| `animals`, `monsters` as properties | one page still names them | only the spawn settings; old names lead there |
| Which respawn setting comes first | configuration and respawn page agree; the FAQ sounds different | the respawn page |

### 21.2 Observed on the original

On 2026-12-24, from outside, with scripted players and by reading files the original wrote. Core 5.9.0, Portals 5.3.0, NetherPortals 5.1.0, Inventories 5.3.7, SignPortals 5.0.4 (the makers' published files), Paper 26.1.2, LuckPerms.

| | Question | Seen | Section |
|---|---|---|---|
| **O1** | How long does work on worlds hold up the server? | the times of 19.1, taken as the time the console command kept the server's thread | 18, 19 |
| **O2** | Names | capitals are kept in lists, the key is lower case; spaces refused; an existing name refused | 3, 4.1 |
| **O3** | Confirmation | three digits, 30 seconds; asked for the main world, too. Confirming that was not tried | 2.5, 5.4 |
| **O4** | Unloaded worlds, players inside | a teleport there fails and loads nothing; unloading and deleting are refused with a hint at `--remove-players` | 4.3, 4.4 |
| **O5** | Rights and limits | with finer permissions the right for the kind alone is not enough. A teleport ordered by the console is refused, too, if the player may not enter or the world is full; a limit of 0 lets nobody in | 9 |
| **O6** | Safe place | with `e:` the player is put exactly there, in survival too: into stone, lava, the air, with or without `--unsafe`. Other kinds were not tried | 7.3 |
| **O7** | Entry fee | items are taken on the way in | 9.3 |
| **O8** | Game mode | the world's mode is given on arrival | 6.1 |
| **O9** | Respawning | without `respawn-world` near the spawn of the same world; with it in that world | 8.4 |
| **O10** | Portals | walking in is enough; without the right a message and nothing else; a price refuses or is taken; the success message comes on arrival | 13 |
| **O11** | Inventories | worlds without a group have their own inventory and experience, which come back on return. With `last_location` on, even an `e:` destination led to the last place | 14 |
| **O12** | Destinations | `a:hub:n` is refused; `ca:` and `ll:` work | 7.1 |
| **O13** | Files | names and structure as used in 16.5; new worlds have `allow-flight: false` | 6, 16.5 |
| **O14** | Lists and colours | as in 2.6; `info` has four pages in the order key, names, id, mode, difficulty, spawn, respawn world; beds, anchors, seed, kind, biome, generator; structures, loading, fee, scale, weather, flight, advancements; healing, hunger, fighting, portals, limit, blacklist | 2.6, 6 |

**Not seen** and still assumptions: everything marked **[A]**; safe places of kinds other than `e:`; sign portals; money as currency; vehicles and beings in portals, whose rules in 13.4 are ours. The architecture plan names the runs that settle them.

## 22. SoulKit, our other plugins and the WASM build

### 22.1 What belongs into SoulKit

SoulKit takes what a second plugin really needs:

| Part | Who needs it besides SoulWorlds |
|---|---|
| **Teleport that never waits:** chunks requested, safe place found in memory, a line above the hotbar, given up after a time | SoulPlots (`visit`, `home`), SoulGuard (`teleport`, `spawn`) |
| **Confirmation with a number** | an option of the confirmation SoulKit has |
| **Work on folders beside the tick:** copy with a limit of speed, rename away, delete later, intent written first | SoulPlots (worlds of plots, backups) |
| **Price in items or money,** asked first, taken later, given back | SoulPlots |
| **Player data in the server's own record,** also for players who are offline | none yet: stays here at first |

There already: commands, settings, messages, finding a world by name, selection from SoulEdit, safe files, protection.

### 22.2 SoulPlots

- Plot worlds are created by SoulPlots with its generator. SoulWorlds lists them, gives them properties and inventories, and can load and unload them.
- **Plots go by the name of the world** as in the original, and stay with it (5.5). With a world that is deleted here they are put aside in any case and come back with it, also under another name; a clone has the same areas, plots and clusters; after an exchange each world has its own.
- **SoulPlots refuses** `regen` as long as plots there have owners, for what they have built would be gone, and `regen`, `clone` and an exchange while it is changing ground there. `delete` it does not refuse: nothing is lost.
- A plot world that was deleted here SoulPlots does not make anew at the next start.
- Plots that are worlds of their own: SoulPlots claims them (17.3) and does loading, unloading and joining itself, or uses 4.4 and 8.3. Both plugins must not do it at once; SoulPlots' plan decides. It has no such worlds yet, so it claims none.

### 22.3 SoulGuard

- **Regions go by the name of the world** as in the original, and stay with it (5.5). SoulGuard notes the identity beside them and says when another world keeps them; with `regions.new-world-starts-empty` that one begins without any. With a world that is deleted here they are put aside in any case and come back with it, also under another name; after an exchange each world has its own. After `regen` the regions stay.
- `clone` copies them, unless there are some already.
- Both can set game mode and flight. **The region wins inside, the world everywhere else;** SoulGuard gives back the world's value on leaving, also one that has changed in the meantime. Both talk about it through SoulKit's event `soulkit:effect`, SoulPlots as well. For flight that takes a SoulGuard and SoulPlots with SoulKit from this version on.
- Fighting, hunger, healing, beings: whoever forbids it wins, since each cancels the event and neither allows what the other has refused. So `pvp: allow` of a region does not help where the world has `pvp` off.
- Protection does not come from SoulWorlds. `access` is a rule for entering a world, not for building.

### 22.4 SoulEdit

- Its history of a world goes by the identity: undoing would write blocks of a deleted world into a new one. After `regen`, and when an earlier state comes back, the identity is the same and the ground is not, so the event gives the world a new history; the former one is back with its ground.
- Its selection makes portals (13.1).

### 22.5 The WASM build

- **Can:** list, properties, destinations, teleports, portals, links, inventories, as far as the server's calls go.
- **Cannot:** everything that touches folders of worlds: clone, regenerate, delete, look at a folder before importing, `deleted/`. A plugin in the sandbox sees only its own folder.
- **No WASM package for now.** The code stays free of anything that hinders one; it is published when Soulshale has calls to delete and copy a world. A manager of worlds that cannot delete one is of little use.

## 23. The first version and what can come later

### 23.1 The first version

| Part | In the first version |
|---|---|
| Worlds (Multiverse-Core) | all commands of sections 4 to 11 except what is listed below |
| Nether and End links (NetherPortals) | everything |
| Portals | everything |
| Inventories | groups, all shares except four optional ones, last location, `view`, `modify`, `give`, `bulkedit`, import |
| Moving over | worlds, anchors, portals, links, groups, inventories, settings |

**Why inventories from the start:** a creative world beside a survival world is the most common reason for a second world, and without separate inventories everything from the creative world ends up in survival.

### 23.2 Later

| What | Why not at once |
|---|---|
| Sign portals | rare; portals do the same and more. Their place is kept (section 15) |
| `economy` as a share | the original calls it flawed itself [IS]; it cannot be made safe with a balance another plugin keeps |
| `recipes`, `advancements`, `game_statistics` as shares | the server keeps them in files of their own, not in the record of 14.7; a crash in between could mix them. Comes when Soulshale changes them together, or with the restriction in writing |
| The other functions and the extensions for other plugins (17.3) | worlds, their properties and work on them are there; portals, links, groups, journeys and sets when a plugin needs them |
| `dumps` as a file | convenient, not needed for moving over |
| Back up a single world | a clone is one already; a backup of its own would add times and limits |
| Suggestions for settings of generators | needs plugins that offer them |

**Waits for Soulshale**

| What | For what |
|---|---|
| Game rules, time, weather and difficulty per world without an operator changing a setting | a plugin that can ask for it |
| WASM package | calls to move and copy a world |

### 23.3 Left out for good

| What | Why |
|---|---|
| Names of commands after the original | our own name |
| `op:` in portals | 13.3 |
| Uploads of `dumps` | privacy |
| The interface for Java plugins, and the plugin that imitates version 4 | the original runs on Soulshale for those who need it |
| Import from MultiInv, WorldInventories, PerWorldInventory | the original has moved it into a plugin of its own; those who need it go by way of the original |
| Import of version 4 files | the original brings them up to date |
| Slime worlds | another format for worlds; Soulshale has its own |
| Settings of section 16.4 | reasons there |

## 24. Licence

- Core, Portals, NetherPortals, Inventories and SignPortals are under the **BSD 3-clause licence** (The Multiverse Team). It would allow taking parts over if its text and the names of the authors are kept. The plugin that imports inventories from elsewhere names no licence, so nothing of it may be used.
- **We do not make use of that.** As in all our plugins, code, messages, help texts, documentation and default files are written new, and nobody who works on SoulWorlds opens the original's source or message files. Its documentation links to them; these links are not followed. Names of subcommands, properties, settings and permissions, defaults and the form of its files are used as facts, so that users find their way.
- The licence forbids advertising with the names of the authors. "Multiverse" appears only where it is needed to say what SoulWorlds replaces or imports. No logo; the page says that there is no connection to the Multiverse Team.
- SoulWorlds is under Apache-2.0.
- This is our reading, not legal advice.

## 25. Decisions on the scope

Settled on 2026-12-24; the sections named follow them.

1. **Names of the commands:** `/worlds`, short `/wo`, besides `/soulworlds`; `/wtp` and `/wspawn`. (2.1)
2. **One plugin** with parts that can be switched off, not five. (16.2)
3. **Deleted worlds stay for 24 hours** and can be brought back; a setting changes it. A kept world never blocks its name, and a command gets rid of it at once. (5.4, 5.5)
4. **First version** with worlds, links, portals and inventories; sign portals later. (23)
5. **No WASM package** until plugins there can delete and copy worlds. (22.5)

Settings files are TOML instead of YAML, as in our other plugins. (16.1)

## 26. Commands and permissions at a glance

All permissions begin with `soulworlds.`; the original's with `multiverse.`. "World": `[world]` may be left out by players.

**`/worlds`, `/wo`** (the original's `/mv`)

| Command | Aliases | Permission | World |
|---|---|---|---|
| anchor set, list, delete | | core.anchor.create, .list, .delete | |
| check | | core.check | |
| clone | | core.clone | |
| config | | core.config | |
| confirm | | core.confirm | |
| coordinates | | core.coord | |
| create | | core.create | |
| debug | | core.debug | |
| delete | | core.delete | |
| deleted, restore **[ours]** | | core.restore | |
| purge-deleted **[ours]** | | core.purgedeleted | |
| dumps *(later)* | | core.dumps | |
| entity-spawn-config info, modify | | core.entityspawnconfig.info, .modify | yes |
| gamerule list, set, reset | | core.gamerule.list, .set | yes |
| generators | | core.generator | |
| help | | help | |
| import | | core.import | |
| info | | core.info | yes |
| list | | core.list.worlds | |
| load, unload, remove | | core.load, .unload, .remove | |
| meta info, modify | | core.meta.info, .modify | yes |
| migrate **[ours]** | | core.migrate | |
| modify set, add, remove, reset | | core.modify | yes |
| purge-entities, purge-all-entities | | core.purge, .purgeall | yes |
| regen | | core.regen | |
| reload | | core.reload | |
| setspawn | | core.spawn.set | |
| spawn | `/wspawn` | core.spawn.self, .other, with finer rights `.<world>` | |
| tp | teleport, `/wtp` | teleport.self.<kind>, .other.<kind>, with finer rights `.<name>` | |
| usage **[ours]** | | core.info | |
| version | | core.version | |
| who, whoall | | core.list.who, .who.all | yes |
| worldborder add, set, center, damage, get, warning | | core.worldborder | yes |

**`/worlds portals`, `/wo p`** (the original's `/mvp`): `config`, `create`, `debug`, `info`, `list`, `modify`, `remove`, `select` with the permission `portal.<command>`; `wand` with `portal.givewand`.

**`/worlds netherportals`, `/wo np`** (the original's `/mvnp`): `link`, `unlink` with `netherportals.<command>`; `list` with `netherportals.show`.

**`/worlds inventories`, `/wo inv`** (the original's `/mvinv`): permissions below `inventories.`

| Command | Permission |
|---|---|
| add-disabled-shares, remove-disabled-shares | adddisabledshares, removedisabledshares |
| add-shares, remove-shares | addshares, removeshares |
| add-worlds, remove-worlds | addworlds, removeworlds |
| bulkedit playerprofile clear, delete, clone-world-group, clone-player; bulkedit undo **[ours]** | bulkedit |
| check-group-conflicts | checkgroupconflict |
| config, reload, toggle | the same words |
| create-group, delete-group | creategroup, deletegroup |
| give | give |
| info, list | info, list |
| playerdata import | importplayerdata |
| view, modify | view, view.modify |

**Without a command:** `access.<world>`; `exempt.<world>`; `bypass.gamemode.<world>`, `bypass.playerlimit.<world>`, `bypass.joinlocation`; `portal.access.<portal>`, `portal.exempt.<portal>`, `portal.fill.<portal>`; `inventories.bypass.world.<world>`, `inventories.bypass.group.<group>`; *later* `signportal.create`, `.use`, `.validate`. `*` in place of a name means all.

## 27. Sources

Read on 2026-12-24, all below `https://mvplugins.org/`.

| Letter | Page |
|---|---|
| [AN] | `core/how-to/manage-anchors` |
| [API] | `core/developers/api-usage`, `core/developers/developer-api-starter`, `netherportals/developers/api-usage`, `inventories/developers/api-usage` |
| [BU] | `core/fundamentals/basic-usage` |
| [C] | `core/fundamentals/commands-usage` |
| [CC] | `mv5/welcome/command-changes`, `mv5/welcome/upgrading` |
| [CF] | `core/reference/configuration-file` |
| [CR] | `core/how-to/customise-world-creation` |
| [D] | `core/reference/destinations` |
| [FE] | `core/how-to/setup-entry-fee` |
| [FQ] | `core/reference/faq` |
| [G] | `core/reference/custom-generator-plugins` |
| [IB] | `inventories/fundamentals/basic-usage` |
| [IC] | `inventories/fundamentals/commands-usage` |
| [IE] | `inventories/how-to/bulkedit-inventory-data` |
| [IF] | `inventories/reference/configuration-file` |
| [IG] | `inventories/how-to/advanced-group-config` |
| [IH] | `inventories/reference/placeholders` |
| [II] | `inventories/how-to/import-playerdata` |
| [IL] | `inventories/how-to/configure-last-location` |
| [IS] | `inventories/reference/shares-list`, `inventories/reference/sharing-details` |
| [L] | `core/how-to/customise-locales` |
| [M] | `core/how-to/world-meta` |
| [NB] | `netherportals/fundamentals/basic-usage` |
| [NC] | `netherportals/fundamentals/commands-usage` |
| [NF] | `netherportals/reference/configuration-file`, `netherportals/reference/faq` |
| [P] | `core/fundamentals/world-properties` |
| [PA] | `portals/how-to/configure-portal-actions` |
| [PB] | `portals/fundamentals/basic-usage` |
| [PC] | `portals/fundamentals/commands-usage` |
| [PD] | `portals/developers/api-usage` |
| [PF] | `portals/reference/configuration-file` |
| [PH] | `core/reference/placeholders` |
| [PL] | `core/reference/permissions-list` |
| [PM] | `portals/how-to/configure-portal-messages` |
| [PP] | `portals/fundamentals/permissions-setup` |
| [PS] | `core/fundamentals/permissions-setup` |
| [RS] | `core/how-to/configure-respawn` |
| [SG] | `signportals/fundamentals/create-sign-style` |
| [SP] | `signportals/fundamentals/create-portal-style` |
| [SR] | `signportals/fundamentals/redstone-teleporting` |
| [WN] | `mv5/whats-new/multiverse-core`, `mv5/whats-new/multiverse-inventories` |

Versions and licences: the projects' pages on https://github.com/Multiverse and https://modrinth.com, 2026-12-24. Soulshale: `docs/worlds.md`, `docs/plugins*.md`, `docs/migration.md`, `docs/architecture/travel.md` and the plugin interface of the development version `e060d9931`, for 5.4 and 5.5 also `37cba522a`.
