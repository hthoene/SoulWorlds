# Changelog

Versions follow [SemVer](https://semver.org); below 1.0 a breaking change raises the middle number.

## Unreleased

- The plugin loads and answers `/worlds version`.
- Worlds with their properties are kept in `worlds.toml`, settings in `config.toml`, each with its last
  five versions. A damaged `worlds.toml` is named with its line and never written over.
- `/worlds reload` reads settings, worlds and texts again and names what is different.
  `/worlds config` shows and sets a setting.
- The engine that creates, imports, loads, unloads and removes worlds: each operation writes what it is
  about to do before it touches a world, so that one cut off by a crash is finished at the next start.
- Players who set out to a world that is being created or loaded arrive as soon as it is open, and turn
  back when it is about to go.
- Built with the SDK of a commit after Soulshale 0.1.0-beta.39, which needs a server of the same state.
- Worlds are loaded at the start, also those of the server's own settings and of other plugins, and
  work on worlds an earlier run has left unfinished goes on.
- `/worlds list`, `who`, `whoall`, `generators`, `info` and `modify` show worlds, who is in them and
  their properties, and change these. Lists have pages in the chat, are whole on the console and take
  a filter.
- `/worlds create`, `import`, `load`, `unload` and `remove` with the switches of the original, but for a
  bonus chest, a single biome and the layers of a flat world.
- `/worlds tp`, `spawn` and `check` take players to worlds, anchors, exact places, other players and
  respawn points, without a tick that waits for a chunk. `setspawn` and `anchor set`, `list` and
  `delete` name places; anchors are kept in `anchors.toml`.
- Access, blacklist, player limit and entry fee of a world hold for these journeys and, with
  `teleport.teleport-intercept`, for teleports of the game and of other plugins. A fee is taken right
  before the step and goes back if nothing comes of it.
- `/worlds help`, `debug` and `confirm`, with the settings `command.confirm-mode`,
  `command.use-confirm-otp`, `command.confirm-timeout` and `misc.global-debug`.
- What is set for a world holds there at once, after a restart and from its first chunk on: game mode,
  flight, hunger, healing, fighting, weather, difficulty, distances, advancements, portals and which
  beings appear. `soulworlds.bypass.gamemode.<world>` leaves a player's game mode alone.
- `/worlds entity-spawn-config`, `purge-entities` and `purge-all-entities` for beings, `gamerule`,
  `worldborder` and `meta`. Beings with a name, tamed ones and those that carry something stay unless
  `--also-named` is given.
- Whoever loses their flight in the air lands softly.
- Nether and End portals lead to the worlds that belong together by name, such as `arena`,
  `arena_nether` and `arena_the_end`, or as `/worlds netherportals link` says. Access, player limit and
  fee hold, beings, things and vehicles come along, and `parts.netherportals` switches it off. Links
  are kept in `links.toml`.
- Whoever has to wait at an End portal or is refused there is put on safe ground beside it, and does not
  fall into the lava below.
- Portals between places and worlds: a box, selected with `/worlds portals wand` or in SoulEdit, that takes
  whoever enters it to a destination, runs a command or leads to another server. They have a price, a
  right of their own, messages, and a filling of water, lava or purple blocks; vehicles and beings go
  through if `portals.portal-usage` allows it. `p:<portal>` is a destination as well. They are kept in
  `portals.toml`, and `parts.portals` switches them off.
- `/worlds clone`, `regen` and `delete` copy a world, make it anew and delete it while the server runs.
  Deleted worlds and old states are kept for 24 hours, at most 20 GB of them, as `[deleted-worlds]`
  says, and their name is free at once. `/worlds deleted` lists them, `restore` brings one back, also
  under another name or in exchange for the present world, and `purge-deleted` lets it go.
- Whoever comes to a world on a vehicle gets its game mode as everybody else.
- Each player's record says which world they are in and which one their bed is in, by identity: nobody
  appears in a new world because it has the name of the old one, and a bed is set aside until its world
  is back. Whoever cannot be where they left the game appears at the main spawn.
- `spawn.first-spawn-override` and `spawn.enable-join-destination` name where players begin. Those who
  have died come back at their bed, in the `respawn-world` of the world, the overworld of a Nether or
  End, or the same world, scattered around its spawn.
- Groups of worlds in `groups.toml` say which worlds share inventory, health, hunger, experience,
  effects and respawn point; every other world has them for itself. The group `default` has the three
  dimensions of the main world. **From now on a world that is in no group begins with an empty
  inventory;** `parts.inventories` switches it all off. What a player does not carry is kept with them
  in the server's own player data, so that a crash neither loses nor doubles an item.
- `inventories.share-handling` gives each game mode a set of its own, puts worlds without a group into
  `default`, and lets `soulworlds.inventories.bypass.world.<world>` and `.group.<group>` keep everything.
  With the share `last_location` worlds and groups lead back to where a player was last; `ll:<world>`
  does so by itself.
- The console names groups that share the same in the same world, and other plugins that exchange
  inventories as well.
- `/worlds inventories` makes and changes groups, and shows what belongs into a world. Two groups that
  would share the same in a world are refused. A world that leaves a group begins with a copy of what
  each player had in it, also for players who are away.
- `/worlds inventories view` and `modify` open what a player has in a world or group, also if they are
  away or in the middle of playing. No item is there twice or lost, and two who edit the same player do
  not overwrite each other. `give` puts new items in.
- `/worlds inventories bulkedit` empties or copies the sets of many players after a question; `@all`
  reaches those who are away at their next visit. `bulkedit undo` takes it back for 24 hours.
- `/worlds create` says that a new world has an inventory of its own, and `regen` how to empty what
  players have in it.
- Worlds come and go by themselves: `unload-empty-after` unloads one after so many minutes without
  players, and `load-on-visit` opens it again for whoever teleports there, takes a portal, joins or comes
  back after a death. `world.most-loaded` limits how many are loaded at once; the one empty the longest
  makes room. Nothing goes while somebody is on the way or a plugin holds chunks in it.
- `/worlds usage` shows players, chunks, beings and size of each loaded world, and the longest time
  SoulWorlds has held up a tick.
- **Other plugins** are asked before something happens to a world, may refuse it with a reason, and hear
  what has become of it: whether it is a copy, has new ground, was deleted, is back or has taken the
  place of another one. They hear of properties, journeys, portals and inventories as well, and can claim
  worlds they look after themselves. `docs/api.md` and the crate `soulworlds-api` describe it.
- SoulGuard, SoulPlots and SoulEdit follow worlds with it: regions and plots go and come back with a
  world and are copied with it, and what was edited does not come into new ground.
- Placeholders `%soulworlds_...%` for worlds and groups, those of the original's names included.
  `api.placeholders` switches them off.
- `/worlds migrate multiverse` takes over worlds, anchors, portals, links, groups, settings and the
  inventories of all players, while everybody plays on. `--dry-run` shows it before. What does not come
  is named with the reason and what to do in `import-report.txt`. The old files stay untouched, and it
  can be repeated or cut off without anybody getting anything twice. The guide is
  `docs/from-multiverse.md`.
- `/worlds inventories playerdata import` gives players what they had in a world on another server.
