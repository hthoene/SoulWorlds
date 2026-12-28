# Changing over from Multiverse

SoulWorlds takes over worlds, anchors, portals, links, groups, settings and what players have from the folders of Multiverse-Core, -Portals, -NetherPortals and -Inventories. The commands, properties and settings are the ones you know; `/mv` is `/worlds` or `/wo` here, and permissions begin with `soulworlds` instead of `multiverse`.

**Stay with Multiverse for now if** you

- have Java plugins that need it: **they do not find Multiverse with SoulWorlds**, because it is not a Java plugin and does not imitate one. Multiverse itself goes on running on Soulshale's layer for Java plugins,
- travel by signs of Multiverse-SignPortals, or share `economy`, `recipes`, `advancements` or `game_statistics` between worlds: [not there yet](#not-there-yet).

## Step by step

1. Make a backup of the server.
2. The files have to be those of version 5. If yours are older, start the old server once with Multiverse 5, which brings them up to date.
3. Stop the server. Take the `.jar` files of Multiverse out of `plugins/`, but **leave the folders `plugins/Multiverse-…`**. Add SoulWorlds. The worlds stay where they are, and so does `players/` or `playerdata/` in the main world: it holds what players carry.
4. **Let nobody in yet.** Whoever plays before the import and gets inventories of their own here keeps those, and the ones in the files are left out.
5. Start it and type `/worlds migrate multiverse --dry-run`. This only shows what would come over and what would not.
6. Type `/worlds migrate multiverse`. The old folders are never changed. Everything that is lost is named with its file, line, reason and what to do, in full in `plugins/soulworlds/import-report.txt`.
7. Worlds, portals and groups are there at once. Players follow one by one beside the game, about 500 a second, and you are told when it is over. Whoever joins meanwhile is done first, so nobody has to wait for it.
8. If it says so, take the worlds it names out of `[extra-worlds]` in `soulshale.toml`, or the server loads them at every start whatever SoulWorlds is told.
9. Give the [permissions](#permissions), restart, and visit some worlds with a player who has inventories in several groups.

| Situation | What to do |
|---|---|
| The old folders are somewhere else | name the folder they lie in: `/worlds migrate multiverse <folder>` |
| There are worlds, portals or groups in SoulWorlds already | they stay as they are; what is new comes, and what differs is named |
| A file is damaged | it is named and left out. Repair it and do the same again |
| You have changed something in the old files | do the same again. Players who have not played here since get it, the others keep what they have |
| The server was stopped or crashed in the middle | it goes on by itself at the next start. Nobody gets anything twice |
| `parts.inventories` is off | worlds and portals come, players do not. Switch it on, restart, and do the same again |
| Items are named that only Paper can read | versions from before Minecraft 1.20.5 wrote them so. Start the old server with a current Paper, open the inventory there once, and take the files from it |
| You bring only a world from another server | copy its folder, `/worlds import <world> <environment>`, then `/worlds inventories playerdata import <world>` gives its players what they had there. `--replace` lets it win over what they have in this world |

## What becomes of the inventories

- **What a player carries is what the server has saved,** never a file of Multiverse, as those are older. The files count for all the other worlds and groups.
- Which one a player carries follows from the world they left the game in.
- The report names for five players the items of each set before and after, so you can compare.
- An item the server does not know, such as one of a mod, is kept and named. The player gets it once the server knows it.
- Whoever is in the files but was never on this server is named and left out; copy their file into the main world's folder of players and do the same again.
- The files of Multiverse-Inventories go by name. A name that nobody can match with a player is named; add it to `playernames.json` if you know who it is.

## What is not taken over

| What | Why |
|---|---|
| Worlds whose folder is not there | there is nothing to load. Bring the folder, then do the same again |
| Generators of Java plugins | the world comes with the name of its generator, but the plugin has to be on this server; its extra settings are not handed over |
| A world with one single biome | the chunks it has stay as they are, new ones get the biomes of the terrain |
| Seed and environment, if `worlds.yml` says something else than the world itself | the world itself is right |
| Portals on signs | [not there yet](#not-there-yet) |
| Commands in portals that begin with `/mv` | they are named, not rewritten: change them to `/worlds …` |
| `op:` in front of a command of a portal | a crash could leave an operator behind. It becomes `console:` where the command does not depend on where the player is; the others are named |
| Texts that refer to Multiverse's language files, those with `@@` in front | they are not ours. Write your own, or `@default` |
| Changed texts and colours | SoulWorlds has [its own](reference.md#settings) |
| An inventory Multiverse wanted to give at the next login | the player keeps what the server has saved |
| Balances | they belong to your plugin for money, not to Multiverse |

## Permissions

SoulWorlds does not read `multiverse.*`. **Put `soulworlds` in place of `multiverse`; the rest stays as it was,** `.<world>` and `.<portal>` included. The rights to get past something are the exception:

| Multiverse | SoulWorlds |
|---|---|
| `multiverse.core.…` | `soulworlds.core.…` |
| `multiverse.teleport.self.<kind>`, `.other.<kind>`, each also with `.<name>` | `soulworlds.teleport.self.<kind>` and so on |
| `multiverse.access.<world>`, `multiverse.exempt.<world>` | `soulworlds.access.<world>`, `soulworlds.exempt.<world>` |
| `multiverse.portal.…`, `multiverse.portal.access.<portal>` | `soulworlds.portal.…`, `soulworlds.portal.access.<portal>` |
| `multiverse.netherportals.…` | `soulworlds.netherportals.…` |
| `multiverse.inventories.…` | `soulworlds.inventories.…` |
| `mv.bypass.gamemode.<world>`, `mv.bypass.playerlimit.<world>`, `mv.bypass.joinlocation` | `soulworlds.bypass.gamemode.<world>` and so on |
| `mvinv.bypass.world.<world>`, `mvinv.bypass.group.<group>` | `soulworlds.inventories.bypass.world.<world>`, `soulworlds.inventories.bypass.group.<group>` |
| none | `soulworlds.core.migrate`, `soulworlds.core.restore`, `soulworlds.core.purgedeleted` |

All permissions with what they allow: [reference](reference.md#permissions). Ready examples for LuckPerms: [who may do what](for-operators.md#who-may-do-what).

## Settings

They have the same names, but stand together in `plugins/soulworlds/config.toml` instead of one `config.yml` for each add-on. The import converts them, and each it cannot use is named if you had changed it.

| Multiverse | SoulWorlds |
|---|---|
| Portals: `portal-creation.*`, `portal-usage.*` | `portals.portal-creation.*`, `portals.portal-usage.*` |
| NetherPortals: all | `netherportals.*` |
| Inventories: `share-handling.*`, `sharables.*` | `inventories.share-handling.*`, `inventories.sharables.*` |
| `portal.use-custom-portal-search`, `portal.custom-portal-search-radius` | `netherportals.portal.*` |
| `messaging.register-papi-hook` | `api.placeholders`, for the placeholders of all parts |
| `world.world-name-format` | none: `netherportals.portal-auto-link-when` says it for both |
| `event-priority.*`, `portal-usage.use-on-move`, `performance.*`, `misc.*-path`, `misc.auto-detect-generator-plugins`, `misc.max-items-size.*` | none: they are about how Multiverse or Paper work inside |
| `messaging.default-locale` | `messages.default-language` |
| `messaging.per-player-locale` | none: everybody reads SoulWorlds in the language of their game if there is a file for it in `lang/`, and English otherwise |
| `messaging.enable-chat-prefix` | not there yet |

New here are `parts`, `commands`, `deleted-worlds`, `limits`, `files`, `api`, `messages` and `colors`: [reference](reference.md#settings).

## What is different

Everything else is meant to work as you know it. If something does not, please [tell us](https://github.com/hthoene/SoulWorlds/issues).

| Difference | Reason |
|---|---|
| `/worlds …` and `/wo …` instead of `/mv …`; `/worlds portals`, `/worlds netherportals` and `/worlds inventories` instead of `/mvp`, `/mvnp` and `/mvinv`; `/wtp` and `/wspawn` instead of `/mvtp` and `/mvspawn`. What follows is the same | SoulWorlds goes by its own name. `commands.extra-names` gives it more, for players who are used to something else |
| One plugin with parts instead of five | a part that is off, as `[parts]` says, costs nothing |
| Worlds are created, copied, made anew and deleted while everybody plays on. Nobody has to leave a world that is copied, so `clone` does not need `--remove-players` | speed |
| Deleted worlds and the old state of those made anew are kept for 24 hours; `/worlds restore` brings them back | loss of data |
| What a player has in other worlds is saved with the player, not in a folder of its own | after a crash items were there twice, or nowhere |
| Two groups that share the same in one world are refused or named | it was never said which of them counts |

The [specification](specification.md#20-differences-from-the-original) has all of it in detail.

## Not there yet

| What | State |
|---|---|
| Portals on signs | planned. The signs stay as they are |
| `economy` as a share | not safe as long as another plugin keeps the balance |
| `recipes`, `advancements`, `game_statistics` as shares | waits for Soulshale; players keep them wherever they go |
| World names in the chat | planned |
| `/worlds dumps` | planned |
