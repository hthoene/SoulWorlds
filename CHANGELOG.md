# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## 0.4.0 (2027-01-01)

- **The pages in SoulPanel are no longer a draft:** SoulWorlds and SoulPanel now talk over version 1.0 of their interface, to which later versions only add. Each can be updated on its own, and SoulPanel 0.1 still shows the pages.

## 0.3.0 (2026-12-31)

- **Needs Soulshale 0.1.0-beta.42 or newer.** On beta.41 and older this version does not start.
- **`files.copy-speed` holds for loaded worlds too,** 200 MB a second by default. 0 copies as fast as the disk allows, as before. Until the copy is done [the world cannot be unloaded](docs/for-operators.md#known-limits).
- `/worlds clone` tells every few seconds how far the copy of a loaded world is, and SoulPanel shows how far each copy is.
- Other worlds can be unloaded and deleted while a loaded one is copied. Only `/worlds unload --no-save` waits.
- `/worlds generators` and the suggestions name each Java plugin that has a generator, such as `bukkit:Terra`, and what other plugins offer with theirs.

## 0.2.0 (2026-12-28)

- **Needs Soulshale 0.1.0-beta.41 or newer.** On beta.40 and older this version does not start.
- **`/worlds clone` leaves everybody where they are.** A loaded world runs on while it is copied, and the main world, its Nether and its End can be copied too. `--remove-players` is accepted and no longer needed.
- `--generator` takes the name of a plugin alone, such as `Terra`, as Multiverse does.
- The pages in the browser can be translated like all other texts: titles, explanations, refusals and questions. They answer in the first language of the browser if there is a file for it in `lang/`. The configuration file stays English.
- `/worlds tp` and `spawn` take selectors with conditions, such as `@a[distance=..5]`.
- `/worlds generators` and the suggestions of `create` and `import` name what plugins have registered.
- `/worlds unload --no-save` and `remove --no-save` say from when the state is that the world has on the disk.
- **Deleting, unloading and making a world anew no longer fail because a plugin is busy there for a moment.** If the server keeps the world, SoulWorlds asks again for up to three seconds.
- Worlds are recognised as before. If you put copies of a map in the place of a world again and again, read [what the original needs](docs/for-operators.md#making-and-importing-worlds) with this Soulshale.
- New worlds can have a bonus chest, flat ones layers of your own, and a world can consist of a single biome.
- `/worlds usage` shows how long the ticks of each world take, and what keeps an empty world loaded: a plugin, `/forceload` or somebody on the way there.
- Whoever travels to a bed or respawn anchor that is gone reads so.
- RCON clients read all answers of commands, also those that take a moment.

## 0.1.0 (2026-12-27)

The first version: many worlds on one server, for Soulshale 0.1.0-beta.40 or newer, with the subcommands, properties and settings Multiverse's users know. [Installation and first steps](README.md), [for server operators](docs/for-operators.md), [reference](docs/reference.md), [changing over from Multiverse](docs/from-multiverse.md).

- **Very untested.** It moves and deletes whole worlds and changes what players carry: try it on a copy of your server first, and read the [known limits](docs/for-operators.md#known-limits).
- **Native only.** Plugins in the sandbox can neither copy nor delete a world, so there is no `soulworlds.wasm`.
- **Your own languages:** put `<language>.json` into `plugins/soulworlds/lang/`, and players whose game is set to it read SoulWorlds in it, with numbers and plurals as usual there. SoulWorlds itself comes in English. [How to add a language](https://github.com/hthoene/SoulKit/blob/main/docs/translating.md)
- **[Not there yet](docs/from-multiverse.md#not-there-yet):** portals on signs, sharing of economy, recipes, advancements and statistics, a bonus chest, flat worlds with layers of your own, worlds of a single biome. Java plugins that need Multiverse do not find it with SoulWorlds.

### Worlds

- `/worlds create`, `import`, `load`, `unload` and `remove` work while everybody plays on. A world can have a seed, a type, a generator of another plugin and properties from the start.
- `/worlds clone` copies a world, `regen` gives it new ground, `delete` deletes it, each beside the game.
- Deleted worlds and the old state of those made anew are kept for 24 hours, at most 20 GB of them (`[deleted-worlds]`), and their name is free at once. `/worlds deleted` lists them, `restore` brings one back, also under another name or in exchange for the present one, `purge-deleted` lets it go.
- A new world under the name of an old one is another world: nobody appears in it because they left the old one, and beds and inventories of the old one do not count there.
- A spawn where nobody can stand is moved to the nearest safe place when a world is made or imported (`adjust-spawn`).
- Work a crash has cut off is finished at the next start.
- Worlds go by themselves after `unload-empty-after` minutes without players and open again for the next visitor. `world.most-loaded` limits how many are loaded.
- Worlds of the server's own settings and of other plugins become known by themselves.
- `/worlds list`, `info`, `who`, `whoall`, `generators`, `deleted` and `usage` tell about worlds, with pages and a filter.

### Rules

- `/worlds modify` sets game mode, difficulty, fighting, flight, hunger, healing, weather, advancements, portals, distances, player limit, entry fee, respawn and more for each world. They hold at once and from its first chunk on.
- `/worlds entity-spawn-config` says which beings appear, how often and how many; `purge-entities` and `purge-all-entities` remove them and leave those with a name, tamed ones and those that carry something.
- `/worlds gamerule` and `worldborder` set game rules and border of each world, `meta` keeps texts of your own.
- With `world.enforce-access` players need a permission for each world, and see no others in the list.

### Travel and portals

- `/worlds tp` and `spawn` lead to worlds, anchors, exact places, other players, beds and portals, look for a safe place, and hold up no tick for a chunk. `setspawn`, `anchor` and `check` go with them.
- Limit, access, blacklist and entry fee count for teleports of the game and of other plugins as well. A fee goes back if nothing comes of the journey.
- Portals are boxes, selected with a wand or SoulEdit, that take whoever enters to a destination, run a command or lead to another server, for a price and with a permission of their own.
- Nether and End portals lead to the worlds that belong together by name, or as `/worlds netherportals link` says.
- `[spawn]` says where players appear the first time, each time they join and after a death.

### Inventories

- Groups of worlds share inventory, ender chest, health, hunger, experience, effects, respawn point and last location, or some of them. Every world without a group has them for itself, also a new one. Each game mode can have a set of its own.
- What a player has in other worlds is kept in the server's own file of the player, so that a crash neither loses nor doubles an item.
- `/worlds inventories view`, `modify` and `give` work for players who are away as well. `bulkedit` empties or copies the sets of many players and can be undone for 24 hours.
- The console names other plugins that exchange inventories too.

### Changing over

- `/worlds migrate multiverse` takes over worlds, anchors, portals, links, groups, settings and the inventories of all players of Multiverse 5 while everybody plays on. `--dry-run` shows it before. What does not come over is named with the reason in `import-report.txt`; the old files stay untouched.
- `/worlds inventories playerdata import` gives players what they had in a world on another server.

### With other plugins

- Regions of SoulGuard, plots of SoulPlots and the history of SoulEdit go and come back with their world and are copied with it.
- Other plugins can refuse what is about to happen to a world, hear what has become of it, and claim worlds of their own: [for developers](docs/for-developers.md).
- Plugins can look up worlds, change their properties without writing over each other, and create, load, copy, make anew, delete and restore them. How work has ended they learn after a crash, too.
- **SoulWorlds in a browser,** with [SoulPanel](https://github.com/hthoene/SoulPanel), as a draft: [pages](docs/for-operators.md#in-a-browser) for worlds, deleted worlds, portals, inventory groups and the settings, with the permissions of the commands.
- Placeholders `%soulworlds_…%` for worlds and groups, also under Multiverse's names.
