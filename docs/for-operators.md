# For server operators

- [Who may do what](#who-may-do-what)
- [Making and importing worlds](#making-and-importing-worlds)
- [Deleting worlds and getting them back](#deleting-worlds-and-getting-them-back)
- [A new world under an old name](#a-new-world-under-an-old-name)
- [Inventories](#inventories)
- [Portals](#portals)
- [Worlds that rest](#worlds-that-rest)
- [Where players appear](#where-players-appear)
- [Together with SoulEdit, SoulGuard and SoulPlots](#together-with-souledit-soulguard-and-soulplots)
- [In a browser](#in-a-browser)
- [Files and backups](#files-and-backups)
- [After a crash](#after-a-crash)
- [Keeping an eye on it](#keeping-an-eye-on-it)
- [Known limits](#known-limits)

Settings are in `plugins/soulworlds/config.toml`, each explained there and in the [reference](reference.md#settings). `/worlds config <setting> <value>` changes one at once; `/worlds reload` reads all files again after you have edited them. A mistake is named with file and line, and the old state stays. Commands are written here as players type them; on the console leave out the `/`.

## Who may do what

**Operators may do everything, everybody else nothing.** A command somebody has no permission for does not exist for them. Most journeys need two permissions: one for the kind of journey, one for where it leads.

| So that players can | they need |
|---|---|
| go to worlds with `/worlds tp` | `soulworlds.teleport.self.w` and `soulworlds.teleport.self.w.<world>` |
| go to the spawn with `/worlds spawn` | `soulworlds.core.spawn.self` and `soulworlds.core.spawn.self.<world>` |
| use a portal | `soulworlds.portal.access.<portal>` |
| see the list of worlds | `soulworlds.core.list.worlds` |
| enter a world at all, if `world.enforce-access` is on | `soulworlds.access.<world>` |

`*` in place of the last name means all of them. With LuckPerms, for everybody:

```
/lp group default permission set soulworlds.core.list.worlds true
/lp group default permission set soulworlds.teleport.self.w true
/lp group default permission set soulworlds.teleport.self.w.* true
/lp group default permission set soulworlds.core.spawn.self true
/lp group default permission set soulworlds.core.spawn.self.* true
/lp group default permission set soulworlds.portal.access.* true
```

For helpers who look after worlds, but may not delete one or make it anew:

```
/lp creategroup staff
/lp group staff permission set soulworlds.core.* true
/lp group staff permission set soulworlds.core.delete false
/lp group staff permission set soulworlds.core.regen false
/lp user Ben parent add staff
```

**A world for some players only:** `/worlds config world.enforce-access true`, then give `soulworlds.access.<world>` for **every** world players may enter, the main one included. Others can go there by no command and no portal, and the world is not in their list. Whoever is inside when the permission is taken away stays until they leave.

- `/worlds modify arena set hidden true` only takes a world out of the lists.
- `player-limit` says how many may be in a world, `0` closes it. `soulworlds.bypass.playerlimit.<world>` gets in all the same.
- An entry fee: `entryfee-enabled`, `entryfee-amount` and `entryfee-currency`, which is an item such as `minecraft:diamond`, or money if a plugin keeps some. `soulworlds.exempt.<world>` pays nothing.
- **This protects nothing inside a world.** Who may build there is up to SoulGuard or SoulPlots.

## Making and importing worlds

```
/worlds create build normal --world-type flat
/worlds create arena normal --seed 42
/worlds create arena_nether nether
```

The game goes on meanwhile. Three worlds called `arena`, `arena_nether` and `arena_the_end` belong together: their Nether and End portals lead to each other. `/worlds netherportals link` sets other ways.

**To bring a world from elsewhere,** copy its folder into the folder of the server or to `world/dimensions/minecraft/`, in lower case letters, then:

```
/worlds import oldspawn normal
```

A world somebody has downloaded, or a copy of one that is here already, is made a world of its own, so nothing mixes them up. For a whole server with Multiverse there is `/worlds migrate multiverse`: [changing over](from-multiverse.md).

**If you put a fresh copy of a map in the place of a world again and again,** take `data/paper/metadata.dat` and `uid.dat` out of the original. Then every copy counts as a new world, and nobody finds there what they had in the last one. If the original was last loaded by Soulshale 0.1.0-beta.40 or older, first let a newer one do that once: `/worlds import`, `/worlds unload`, then take out the two files. Without that every copy with the same name counts as the same world.

| Command | What becomes of the world |
|---|---|
| `/worlds unload arena` | It is closed and stays known. `/worlds load arena` opens it |
| `/worlds remove arena` | SoulWorlds forgets it, its folder stays. `/worlds import arena normal` takes it in again |
| `/worlds clone arena arena2` | There is a second one with the same ground and rules. A loaded world runs on, and players stay in it: the copy has what was there when the copying began. With a large world you are told every few seconds how far it is |
| `/worlds regen arena` | It gets new ground. Who may do what, inventories and portals stay |
| `/worlds delete arena` | It is gone, and [can come back](#deleting-worlds-and-getting-them-back) |

- **If players are in it,** these commands but `clone` are refused unless you add `--remove-players`. That sends them to the main world.
- **The main world, its Nether and its End** can be copied, but not deleted, unloaded or made anew.
- **Worlds in `[extra-worlds]` of `soulshale.toml`** are loaded by the server at every start. Take them out there before you remove or delete them.

## Deleting worlds and getting them back

`/worlds delete arena` asks first and wants the number it shows: `/worlds confirm 187`. The world then goes into `plugins/soulworlds/deleted/`, where it stays for 24 hours.

```
/worlds deleted                       what is kept, how long and how large
/worlds restore arena                 brings it back; if several had this name, it lists them
/worlds restore #3                    brings back this one
/worlds restore #3 as arena-old       under another name
/worlds restore #3 exchange           in place of the arena there is now, which is kept in turn
/worlds purge-deleted #3              deletes it for good; * for all of them
```

What a player had in the world comes back with it, and so do its properties, game rules, border and portals.

**A deleted world costs as much of the disk as before,** until its time is over. The answer to `delete` says how much, `/worlds deleted` shows it for each. That is why there are two limits:

| Setting | Default | |
|---|---|---|
| `deleted-worlds.keep-for` | 24 | hours. 0 keeps nothing |
| `deleted-worlds.at-most` | 20 | gigabytes for all of them. The oldest go first, but the newest never within its first hour. 0 is no limit |

**When the disk is nearly full:** `/worlds delete arena --now` keeps nothing, `/worlds purge-deleted *` lets go of everything that is kept. What `regen` replaces is kept in the same way.

## A new world under an old name

As soon as `arena` is deleted, its name is free. A new `arena` is another world to SoulWorlds, whatever it is called:

| What was about the old one | In the new one |
|---|---|
| Inventories, health, experience | everybody begins anew, unless a [group](#inventories) shares them |
| Players who left the game in the old one | appear at the main spawn, not somewhere in the new ground |
| Beds and respawn anchors | do not count; they do again once the old world is back |
| Regions, plots, SoulEdit's history | stay with the old one: [with our other plugins](#together-with-souledit-soulguard-and-soulplots) |
| Permissions such as `soulworlds.access.arena` | count for the new one as well: they go by the name |
| **`/trim undo`** | **do not use it for what was trimmed before the old world went:** the server goes by the name and could put old chunks into the new world |

`/worlds regen arena` is different: it stays the same world with new ground. Players keep what they had in it. To empty that, type `/worlds inventories bulkedit playerprofile clear @all world=arena`, which the answer to `regen` also says.

**Worlds that are made anew by a plan,** such as a mine each week: `regen` is what you want. The console is asked as well; `/worlds config command.confirm-mode disable_console` lets a plugin for schedules do it.

## Inventories

**A new world has everything for itself:** inventory, ender chest, health, hunger, experience, effects and respawn point. Whoever goes there begins with nothing and gets their things back on leaving. The main world, its Nether and its End share all of it, as the group `default`.

A group says which worlds share what:

```
/worlds inventories add-worlds default build                 build has the same as the main world
/worlds inventories create-group games arena,lobby all       a group of its own, in which all is the same
/worlds inventories create-group chests mine,farm inventory  only the inventory is the same
/worlds inventories info build                               what holds in a world
```

- **A new group is empty.** Its answer shows the command that gives it what players have in one of its worlds. Whoever leaves a group with a world begins there with a copy, so nobody loses anything.
- [What can be shared](reference.md#shares): `all`, `inventory`, `health`, `experience` and others; `all,-experience` leaves something out. Two groups that would share the same in one world are refused.
- **Each game mode for itself:** `/worlds config inventories.share-handling.enable-gamemode-share-handling true`. Then what somebody has in creative never comes into survival, also in the same world.
- **Back to where one was last:** `/worlds inventories toggle last_location`; or go to `ll:arena` for a single time.
- `/worlds inventories view Anna arena` shows what somebody has there, `modify` lets you take and put, also if they are away. `bulkedit` empties or copies the sets of many, and `/worlds inventories bulkedit undo` takes that back for 24 hours.

**Everything a player has in other worlds is kept in the player's own file of the server,** `world/players/data/`. So a crash neither doubles nor loses an item, and a backup of the main world has all inventories.

### When two plugins split inventories

Only one may. If another one exchanges what players carry at the same moment, items are lost or there twice. SoulWorlds knows Multiverse-Inventories, PerWorldInventory, MyWorlds, MultiInv and WorldInventories and says so on the console at the start. Then

- take the other one out, or switch this off in its settings, **or**
- set `parts.inventories` to `false` here and restart. What players carry stays with them; what is put away for other worlds stays in their files and is there again when you switch it on.

## Portals

1. `/worlds portals wand` gives you a tool. Click one corner with the left button and the opposite one with the right button. A selection of SoulEdit works as well.
2. `/worlds portals create tomine mine` makes a portal of the box that leads to the world `mine`.
3. Give players `soulworlds.portal.access.tomine`, or let everybody through: `/worlds config portals.portal-usage.enforce-portal-access false`.

The destination can be a world, an anchor `a:hub`, an exact place `e:mine:10,64,-3`, another portal `p:<portal>` and [more](reference.md#travel). If it does nothing for somebody, `/worlds portals debug on` tells you in the chat which portal you are in and what it would do.

```
/worlds portals modify tomine price 2
/worlds portals modify tomine currency minecraft:diamond
/worlds portals modify tomine action-type command
/worlds portals modify tomine action "console: give %player% apple"
```

- `action-type` clears the action, so set `action` after it.
- With `action-type server` a portal leads to another server behind the same proxy.
- Beings and vehicles go through only with `teleport-non-players` on that portal.

## Worlds that rest

A loaded world costs a little even when nobody is there, and memory. For worlds that are visited now and then:

```
/worlds modify mine set unload-empty-after 10
/worlds config world.most-loaded 8
```

The first closes `mine` after ten minutes without players. The second loads at most eight worlds besides the main one with its Nether and End; the one that is empty the longest makes room. Whoever goes there by a command or portal, joins or comes back after a death opens the world again and waits a moment.

- **Nothing happens in a world that rests:** no crops, no furnaces, no hoppers. Leave worlds with farms loaded.
- A chunk that is held by `/forceload` or a plugin keeps the world open; the console says so once.
- After a way through a portal the server itself holds the place for 15 seconds, so a world goes only after that.
- A world you unload yourself stays closed for visitors until the next start, unless its `load-on-visit` is `true`. With `auto-load` at `false` the start does not open it either.

## Where players appear

| When | Setting |
|---|---|
| The very first time | `spawn.first-spawn-override` and `spawn.first-spawn-location` |
| Each time they join | `spawn.enable-join-destination` and `spawn.join-destination` |
| After a death | their bed or anchor; else `respawn-world` of the world, the overworld of a Nether or End, or the spawn of the same world |

With `world.enforce-access` on, a first spawn in a world somebody may not enter does not work: they appear in the main world, and the console says why.

## Together with SoulEdit, SoulGuard and SoulPlots

All of them work without each other. If they are there, what belongs to a world stays with it, and you do nothing for it:

| Here | Regions of SoulGuard | Plots of SoulPlots | History of SoulEdit |
|---|---|---|---|
| `delete` | put aside | put aside | does not come into a new world |
| `restore`, also under another name | back | back | back under the former name; under another one it begins with none |
| `clone` | copied | copied | the copy begins with none |
| `restore … exchange` | each world has its own | each world has its own | each state has its own |
| `regen` | stay | refused while a plot has an owner | begins anew |

- **Game mode and flight:** inside a region or plot its value holds, everywhere else that of the world.
- **Fighting, hunger, healing, beings:** whoever forbids it wins. `pvp: allow` of a region does not help where the world has `pvp` off.
- **If a world was exchanged without SoulWorlds,** by hand or from a backup, the others can only guess whether it is the same one. By default regions and plots stay with the name, and SoulEdit's history does not. What one of them has put aside by mistake comes back with `/rg takeback -w <world>`, `/plot takeback <area>` or `/souledit takeback <world>`.
- Portals are made from SoulEdit's selection as well as from the wand.

## In a browser

**This is a draft** and can still change. With [SoulPanel](https://github.com/hthoene/SoulPanel) SoulWorlds has five pages there. Without it nothing runs.

| Page | What it does |
|---|---|
| Worlds | all worlds with their players, alias and inventory groups, with search by name and alias and filters; changes every property of `/worlds modify`. Buttons create, load, unload, copy, make anew and delete a world, take it off the list, set a game rule and move the spawn |
| Deleted worlds | what is kept, why, until when and how large; brings a world back, also under another name or in the place of the present one, or deletes it for good |
| Portals | makes, changes and removes portals |
| Inventory groups | makes, changes and removes groups: their worlds and what they share |
| Settings | everything in `config.toml` |

- **Who may:** whoever may do it with commands. A player needs the same permissions as for `/worlds modify`, `/worlds delete` and the others, and has to be in the game, since the server knows their permissions only then. The console may do everything. For settings SoulPanel also decides, by how much power a setting gives.
- **It asks before something is lost,** as the commands do. Where players still are, nothing is done unless "Send players away first" is on.
- **Work on a world goes on** if the browser is closed, and the page says how it ended, also after a crash. It cannot be stopped: work that has begun is finished. It counts for `api.max-open-orders`.
- **Two people at once:** if somebody else has changed the same value meanwhile, in a browser, with a command or in the file, the page shows both and you decide.
- **Files edited by hand are not written over.** Only the lines that change are written; comments and everything else stay. What you have edited counts after `/worlds reload`, as always.
- **Not there:** importing worlds, anchors, links between Nether and End, the world border, what players carry, and moving over from Multiverse. The size of a loaded world is not shown, since the whole folder would have to be read for it.
- **To switch it off:** `denied-plugins = ["soulpanel"]` in the section `[api]` of `config.toml`.

## Files and backups

| Where | What |
|---|---|
| `world/dimensions/minecraft/<name>/` | the worlds. One that was imported from a folder beside `world/` stays there |
| `world/players/data/` | the players, with what they have in every world |
| `plugins/soulworlds/config.toml` | settings |
| `plugins/soulworlds/worlds.toml`, `groups.toml`, `portals.toml`, `links.toml`, `anchors.toml` | worlds with their properties, groups, portals, links, places |
| `plugins/soulworlds/versions/` | the last five states of each of these files |
| `plugins/soulworlds/deleted/` | deleted worlds. **It can be large** |

**The server's own backup (`/soulshale backup`) has all worlds in it, also those that rest or are in folders of their own, but not `plugins/`.** Copy `plugins/soulworlds/` besides, `deleted/` only if you want it. Both belong together: take and restore them from the same time. Do not copy a world by hand while it is loaded.

To take a world to another server: `/worlds unload arena`, copy its folder, `/worlds load arena`.

If one of the files is damaged, SoulWorlds names the line, never writes over it, and you can take the last good one from `versions/`.

## After a crash

There is nothing to do. SoulWorlds writes down what it is about to do before it touches a world, and finishes it at the next start:

| The server went down while | At the next start |
|---|---|
| a world was created | it is made again with the same seed |
| it was copied | the half copy is deleted and named on the console; do it again. The world it came from was only read |
| it was made anew | it is finished; if that fails, the old one is put back |
| it was deleted, restored or exchanged | it is finished |
| it was loaded or unloaded | nothing is left to finish: the worlds that open by themselves open, as at every start |
| a deleted one was purged | it is gone or still in `/worlds deleted`. Then purge it again |
| players were taken over from Multiverse, or a `bulkedit` was going on | it goes on, and nobody gets anything twice |

**Players have every item once:** what they carry and what is put away are saved in one step. As always after a crash they are where the last save has them. Loss of power has not been tried yet; a server that was only killed has, many times.

**A journey is paid once:** if the server is killed between an entrance fee and the arrival, the player has the money or items back after the start. That is certain if the plugin with the money takes payments with a number, as Soulshale's interface offers it. With others SoulWorlds compares balances, and names what it cannot decide on the console and in `payments-open.log`.

## Keeping an eye on it

- `/worlds list` shows all worlds and why one could not be loaded, `/worlds info arena` everything about one.
- `/worlds usage` shows how long the ticks of each loaded world take, its players, chunks, beings and size, what keeps it loaded while nobody is there, and the longest time SoulWorlds itself has held up a tick.
- Over RCON you read the answers of commands that take a moment too, for up to 5 seconds; what comes later is in the log.
- `/worlds debug 1` tells the console which worlds change, 2 and 3 tell more, `/worlds debug 0` ends it.
- `[parts]` switches off portals, links between Nether and End, and inventories. A part that is off has no commands and costs nothing.
- `[messages]`, `[colors]` and files in `plugins/soulworlds/lang/` change how it talks.

## Known limits

**Very untested.** No real server has used SoulWorlds so far. Tried are a test server with up to 25 scripted players, 1,003 known worlds and files of 50,000 players. Not tried are a loss of power, hundreds of players at a time, and anything but Linux on x86_64.

| What | How it is |
|---|---|
| Copying a loaded world | keeps to `files.copy-speed`, 200 MB a second by default, and to 1 GB of the disk that stays free. **The slower, the longer:** until the copy is done the world cannot be unloaded, deleted or made anew, `/worlds unload --no-save` of other worlds waits, and a stop of the server ends the copy, so that you have to begin again. 5 GB take 25 seconds at 200 MB a second and over 4 minutes at 20. If a plugin stores the chunks or the players itself, the world is closed while it is copied, and the main world cannot be copied |
| Unloading or deleting a world right after somebody set out for it | may be refused once, for mostly less than a second, while the server still makes a chunk there. Do it again |
| An empty loaded world | costs the server 0.016 to 0.026 ms in every tick. Let worlds [rest](#worlds-that-rest) |
| Another generator for a world that exists | cannot be set. Make a new world |
| Generators of Java plugins | `/worlds generators` lists the plugins, not what each one offers: that stands in its own documentation. Type it behind the name, `Terra:<id>`, as in Multiverse |
| `/trim undo` | must not be used across a [new world under an old name](#a-new-world-under-an-old-name) |
| Portals on signs, world names in the chat, `/worlds dumps` | not there yet |
| `economy`, `recipes`, `advancements` and `game_statistics` for each world | not there yet: players keep them wherever they go |
| Java plugins that need Multiverse | do not find it here |
| A WASM build | there is none: plugins in the sandbox can neither copy nor delete a world |

**Tick times** were measured on a shared and busy machine with 32 threads, whose load is given each time, so on a quiet one they should be lower:

| What | Longest whole tick, in the middle of the runs | Load |
|---|---|---|
| nothing, 20 players walk about | 4.9 ms | 40 |
| creating or loading a world meanwhile | 5.0 ms | 40 |
| unloading one | 4.4 ms | 40 |
| creating or loading one and going there | 11 to 13 ms | 40 |

- Single ticks took up to 50 ms in all of these, and up to 17 ms while nothing was going on.
- **When a player changes to another world,** the server itself needs a tick of 10 to 55 ms now and then (load 14 to 23), once 123 ms right after the start.
- Taking over 50,000 players from Multiverse took 138 seconds beside the game, with a longest tick of 166 ms at a load of 80.
