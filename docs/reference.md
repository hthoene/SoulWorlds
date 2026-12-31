<!-- Written from the code by a test, see its end for how. Do not edit. -->

# Reference

Every command, permission, placeholder and setting of SoulWorlds. How to use them is in the pages
[for server operators](for-operators.md) and [for developers](for-developers.md), all rules and what is
still to come in the [specification](specification.md).

`<name>` has to be typed, `[name]` can be left out.

## Worlds

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds create <name> <environment> [--seed <seed>] [--generator <generator>] [--world-type <world_type>] [--generator-settings <generator_settings>] [--biome <biome>] [--no-structures] [--no-adjust-spawn] [--force-spawn-position <spawn>] [--generate-bonus-chest] [--properties <properties>]`

Makes a new world.

- `name` – a name of letters, digits, _, - and .
- `environment` – one of: normal, nether, the_end
- `--seed` – What the terrain comes from. Without it, a random one. (a number or a text)
- `--generator` – What makes the terrain. /worlds generators lists them. (one of the server, such as void, or the name of a plugin's: \<name>[:\<id>])
- `--world-type` – Another terrain of the game, only for normal worlds. (one of: normal, flat, amplified, large_biomes)
- `--generator-settings` – The layers of a flat world, and its biome, as in server.properties. (such as {"layers":[{"block":"stone","height":3}],"biome":"desert"})
- `--biome` – One biome everywhere, for usual and flat worlds. (@single:\<biome>, such as @single:desert)
- `--no-structures` – No villages, temples and so on.
- `--no-adjust-spawn` – An unsafe spawn is not corrected.
- `--force-spawn-position`, `-f` – Where the world begins, instead of a place that is searched. (x,y,z or x,y,z:pitch:yaw)
- `--generate-bonus-chest`, `-c` – A chest with some things for the beginning stands near the spawn.
- `--properties` – Properties it has from the first moment. (such as pvp=false,hunger=false)
- Permission: `soulworlds.core.create`

### `/worlds import <name> <environment> [--generator <generator>] [--no-adjust-spawn] [--skip-folder-check]`

Takes in a world whose folder is there.

- `name` – a name of letters, digits, _, - and .
- `environment` – one of: normal, nether, the_end
- `--generator` – What makes the terrain that is still to come. (one of the server, such as void, or the name of a plugin's: \<name>[:\<id>])
- `--no-adjust-spawn` – An unsafe spawn is not corrected.
- `--skip-folder-check` – The folder is not looked at before the server opens it.
- Permission: `soulworlds.core.import`

### `/worlds load <world> [--skip-folder-check]`

Loads a world that is known.

- `world` – the name, key or alias of a world
- `--skip-folder-check` – The folder is not looked at before the server opens it.
- Permission: `soulworlds.core.load`

### `/worlds remove <world> [--remove-players] [--no-save] [--keep-loaded] [--no-unload-bukkit-world]`

Forgets a world. Its folder stays.

- `world` – the name, key or alias of a world
- `--remove-players`, `-r` – Players in it go to the spawn of the main world first.
- `--no-save` – What has changed since the last save is lost.
- `--keep-loaded` – It stays loaded until the server stops.
- `--no-unload-bukkit-world` – The same as --keep-loaded.
- Permission: `soulworlds.core.remove`

### `/worlds unload <world> [--remove-players] [--no-save]`

Unloads a world. It stays known.

- `world` – the name, key or alias of a world
- `--remove-players`, `-r` – Players in it go to the spawn of the main world first.
- `--no-save` – What has changed since the last save is lost.
- Permission: `soulworlds.core.unload`

## Copying, making anew, deleting

A deleted world, and the old state of one that was made anew, is kept for a while and has a number
such as `#3`. Its name is free at once. `delete`, `regen`, `purge-deleted` and an exchange ask first.

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds clone <world> <name> [--reset-world-config] [--reset-gamerules] [--reset-world-border] [--remove-players]`

Copies a world, with its properties, game rules and border.

- `world` – the name, key or alias of a world
- `name` – a name of letters, digits, _, - and .
- `--reset-world-config` – The properties begin with the defaults.
- `--reset-gamerules` – The game rules begin with the defaults.
- `--reset-world-border` – The border begins with the default.
- `--remove-players`, `-r` – Only if the server cannot copy a loaded world: players in it go to the spawn of the main world and come back afterwards.
- Permission: `soulworlds.core.clone`

### `/worlds regen <world> [--seed [seed]] [--reset-world-config] [--reset-gamerules] [--reset-world-border] [--remove-players]`

Makes a world anew. Its old state is kept for a while.

- `world` – the name, key or alias of a world
- `--seed`, `-s` – Another terrain: from this seed, or from a random one. (a number or a text)
- `--reset-world-config` – The properties begin with the defaults.
- `--reset-gamerules` – The game rules begin with the defaults.
- `--reset-world-border` – The border begins with the default.
- `--remove-players`, `-r` – Players in it go to the spawn of the main world and come back afterwards.
- Permission: `soulworlds.core.regen`

### `/worlds delete <world> [--remove-players] [--now]`

Deletes a world. It is kept for a while, and its name is free at once.

- `world` – the name, key or alias of a world
- `--remove-players`, `-r` – Players in it go to the spawn of the main world first.
- `--now` – It is not kept.
- Permission: `soulworlds.core.delete`

### `/worlds deleted [--page <page>] [--filter <filter>]`

Lists deleted worlds and old states that can still be brought back.

- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.restore`

### `/worlds restore <world> [how] [name] [--remove-players]`

Brings a kept world back, under its name or another one, or in exchange for the present one.

- `world` – a kept world, by its number such as #3 or the name it had
- `how` – one of: as, exchange
- `name` – a name of letters, digits, _, - and .
- `--remove-players`, `-r` – Players in the present world go to the spawn of the main world and come back afterwards.
- Permission: `soulworlds.core.restore`

### `/worlds purge-deleted <world>`

Deletes kept worlds for good.

- `world` – a kept world, by its number such as #3 or the name it had, or \* for all
- Permission: `soulworlds.core.purgedeleted`

## Travel

A destination is one of these:

- `arena`, `w:arena`, `w:arena:se`: the spawn of a world, perhaps with the direction to look
- `a:hub`: an anchor
- `e:arena:10,64,-3`, `e:arena:~,~5,~:0:90`: exactly there, `~` counts from the player, and pitch and
  yaw can follow; `e:@here` is where the player is
- `pl:Kim`: to a player
- `ca:arena:10,64,-3:-45:90:2`: there, and thrown with this pitch, yaw and speed
- `r:Kim`, `r:@self`: where somebody respawns
- `p:exit`, `p:exit:n`: the middle of a portal, perhaps with the direction to look
- `ll:arena`: where the player was last in this world, once the share `last_location` is switched on

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds anchor delete <name>`

Takes the name from a place.

- `name` – the name of an anchor
- Permission: `soulworlds.core.anchor.delete`

### `/worlds anchor list [--page <page>] [--filter <filter>]`

Lists the places with names.

- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.anchor.list`

### `/worlds anchor set <name> [location]`

Gives the place where you stand, or another one, a name. An anchor with this name moves.

- `name` – a name of letters and digits
- `location` – [world:]x,y,z[,pitch,yaw]
- Permission: `soulworlds.core.anchor.create`

### `/worlds check <destination>`

Tells whether you may go somewhere, and if not, why.

- `destination` – a world, or a destination such as w:arena:n, a:hub, e:arena:10,64,-3, pl:Kim, p:exit or r:@self
- Permission: `soulworlds.core.check`
- Only for players in the game

### `/worlds setspawn [location]`

Makes the place where you stand, or another one, the spawn of its world.

- `location` – [world:]x,y,z[,pitch,yaw]
- Permission: `soulworlds.core.spawn.set`

### `/worlds spawn [players] [--unsafe]`

Takes you or others to the spawn of the world they are in.

- Also: `/wspawn`
- `players` – names with commas between them, @a, @s, @p, @r or a selector such as @a[distance=..5]
- `--unsafe` – Goes there also if it is not safe.
- Permission: `soulworlds.core.spawn.self`, depends on the arguments

### `/worlds tp [players] <destination> [--unsafe]`

Takes you or others to a world or another destination.

- Also: `/worlds teleport`, `/wtp`
- `players` – names with commas between them, @a, @s, @p, @r or a selector such as @a[distance=..5]
- `destination` – a world, or a destination such as w:arena:n, a:hub, e:arena:10,64,-3, pl:Kim, p:exit or r:@self
- `--unsafe` – Goes there also if it is not safe.
- Permission: `soulworlds.teleport.self.w`, depends on the arguments

## Lists

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds generators [--page <page>] [--filter <filter>]`

Lists what can make the terrain of a world.

- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.generator`

### `/worlds who [world]`

Names the players in a world.

- `world` – the name, key or alias of a world
- Permission: `soulworlds.core.list.who`

### `/worlds whoall [--page <page>] [--filter <filter>]`

Names everybody in the game by world.

- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.who.all`

### `/worlds list [--raw] [--page <page>] [--filter <filter>]`

Lists all worlds, loaded or not.

- `--raw` – Names instead of aliases.
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.list.worlds`

## Properties

Each world has its own. [Below](#properties-of-worlds) is what there is.

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds modify [world] <action> <property> [value]`

Changes a property of a world.

- `world` – the name, key or alias of a world
- `action` – one of: set, add, remove, reset
- `property` – the name of a property
- `value` – what it shall be; for a list values with commas between them
- Permission: `soulworlds.core.modify`

### `/worlds info [world] [--page <page>] [--filter <filter>]`

Shows what is known about a world, and its properties.

- `world` – the name, key or alias of a world
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.info`

### `/worlds meta info [world] [--page <page>] [--filter <filter>]`

Shows texts other plugins find at a world.

- `world` – the name, key or alias of a world
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.meta.info`

### `/worlds meta modify [world] <action> <key> [value]`

Changes a text other plugins find at a world.

- `world` – the name, key or alias of a world
- `action` – one of: set, remove
- `key` – a text; put it in quotes if it contains spaces
- `value` – the text
- Permission: `soulworlds.core.meta.modify`

## Portals between worlds

Worlds that nobody has linked belong together by their names, such as `arena`, `arena_nether` and
`arena_the_end`. `np` is short for `netherportals`. Without `parts.netherportals` these commands do not
exist. Links are in `plugins/soulworlds/links.toml`.

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds netherportals link <portal> [from] <to> [--bidirectional]`

Lets the Nether or End portals of the world you are in, or another one, lead to a world. A world that is linked to itself has them switched off.

- Also: `/worlds np link`
- `portal` – one of: nether, end
- `from` – the name, key or alias of a world
- `to` – the name, key or alias of a world
- `--bidirectional`, `-b` – Links the way back as well.
- Permission: `soulworlds.netherportals.link`

### `/worlds netherportals list [portal] [--page <page>] [--filter <filter>]`

Lists where Nether and End portals lead.

- Also: `/worlds np list`
- `portal` – one of: nether, end
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.netherportals.show`

### `/worlds netherportals unlink <portal> [from] [--bidirectional]`

Takes a link away, so that the names of the worlds count again.

- Also: `/worlds np unlink`
- `portal` – one of: nether, end
- `from` – the name, key or alias of a world
- `--bidirectional`, `-b` – Takes the link back away as well, if there is one.
- Permission: `soulworlds.netherportals.unlink`

## Portals

Boxes that do something with whoever enters them. `p` is short for `portals`. If SoulEdit is there, its
selection is used and its wand, else the one of `/worlds portals wand`. [Below](#properties-of-portals)
is what a portal has besides `location` and `destination`. Without `parts.portals` these commands do not
exist. Portals are in `plugins/soulworlds/portals.toml`.

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds portals config <setting> [value]`

Shows or sets a setting of portals.

- Also: `/worlds p config`
- `setting` – a setting such as messages.prefix
- `value` – a text up to the end of the line
- Permission: `soulworlds.portal.config`

### `/worlds portals create <name> [destination]`

Makes the selected box a portal, perhaps with where it leads.

- Also: `/worlds p create`
- `name` – a name of letters and digits
- `destination` – a world, or a destination such as w:arena:n, a:hub, e:arena:10,64,-3, pl:Kim, p:exit or r:@self
- Permission: `soulworlds.portal.create`

### `/worlds portals debug [on]`

Portals tell you what they are instead of working.

- Also: `/worlds p debug`
- `on` – one of: on, off
- Permission: `soulworlds.portal.debug`

### `/worlds portals info [portal]`

Shows what is known about a portal, and its properties.

- Also: `/worlds p info`
- `portal` – the name of a portal
- Permission: `soulworlds.portal.info`

### `/worlds portals list [which] [number] [--page <page>] [--filter <filter>]`

Lists portals.

- Also: `/worlds p list`
- `which` – a world, a part of the text, or a regular expression
- `number` – a whole number from 1 to 100000
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.portal.list`

### `/worlds portals modify [portal] <property> <value>`

Changes the portal you have selected, or another one.

- Also: `/worlds p modify`
- `portal` – the name of a portal
- `property` – the name of a property
- `value` – what it shall be; @selected-region is the box you have selected
- Permission: `soulworlds.portal.modify`

### `/worlds portals remove <portal>`

Takes a portal away. Its blocks stay.

- Also: `/worlds p remove`
- `portal` – the name of a portal
- Permission: `soulworlds.portal.remove`

### `/worlds portals select [portal]`

Selects a portal for the next commands, or tells which one is.

- Also: `/worlds p select`
- `portal` – the name of a portal
- Permission: `soulworlds.portal.select`

### `/worlds portals wand`

Gives you the tool to select a box.

- Also: `/worlds p wand`
- Permission: `soulworlds.portal.givewand`

## Inventories

What a group [shares](#shares) is the same in all its worlds; everything else each world has for itself.
`bulkedit` asks first. It reaches players who are away as well, at their next visit, and
`bulkedit undo` takes it back for 24 hours, also after a restart. `modify` takes items out and puts
some in while the player goes on playing, and no item is there twice or lost.

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds inventories add-disabled-shares <group> <shares>`

Lets a group leave shares alone: players keep there what they come with.

- Also: `/worlds inv add-disabled-shares`
- `group` – the name of a group
- `shares` – shares with commas between them, such as all or inventory,health; a minus takes one out
- Permission: `soulworlds.inventories.adddisabledshares`

### `/worlds inventories add-shares <group> <shares>`

Lets the worlds of a group share more.

- Also: `/worlds inv add-shares`
- `group` – the name of a group
- `shares` – shares with commas between them, such as all or inventory,health; a minus takes one out
- Permission: `soulworlds.inventories.addshares`

### `/worlds inventories add-worlds <group> <worlds> [--skip-exist-check]`

Adds worlds to a group, by name or by a pattern such as arena_\*.

- Also: `/worlds inv add-worlds`
- `group` – the name of a group
- `worlds` – worlds with commas between them; also patterns such as arena_\*, or r= and a regular expression
- `--skip-exist-check` – Also worlds that are not there yet.
- Permission: `soulworlds.inventories.addworlds`

### `/worlds inventories bulkedit playerprofile clear <players> <of> [modes] [--include-groups-worlds]`

Empties everything many players have in worlds and groups.

- Also: `/worlds inv bulkedit playerprofile clear`
- `players` – players with commas between them, or @all
- `of` – @all, or worlds and groups such as world=arena,mine;group=default
- `modes` – game modes with commas between them, or @all
- `--include-groups-worlds`, `-i` – Also what the worlds of the groups have for themselves.
- Permission: `soulworlds.inventories.bulkedit`

### `/worlds inventories bulkedit playerprofile clone-world-group <players> <from> <to> [modes] [--include-groups-worlds]`

Gives worlds and groups what many players have in another one.

- Also: `/worlds inv bulkedit playerprofile clone-world-group`
- `players` – players with commas between them, or @all
- `from` – @all, or worlds and groups such as world=arena,mine;group=default
- `to` – @all, or worlds and groups such as world=arena,mine;group=default
- `modes` – game modes with commas between them, or @all
- `--include-groups-worlds`, `-i` – Also into what the worlds of the groups have for themselves.
- Permission: `soulworlds.inventories.bulkedit`

### `/worlds inventories bulkedit playerprofile clone-player <from> <to> <of> [modes] [--include-groups-worlds]`

Gives many players what another one has in worlds and groups.

- Also: `/worlds inv bulkedit playerprofile clone-player`
- `from` – the name or UUID of a player
- `to` – players with commas between them, or @all
- `of` – @all, or worlds and groups such as world=arena,mine;group=default
- `modes` – game modes with commas between them, or @all
- `--include-groups-worlds`, `-i` – Also what the worlds of the groups have for themselves.
- Permission: `soulworlds.inventories.bulkedit`

### `/worlds inventories bulkedit playerprofile delete <shares> <players> <of> [modes] [--include-groups-worlds]`

Empties some shares of many players in worlds and groups.

- Also: `/worlds inv bulkedit playerprofile delete`
- `shares` – shares with commas between them, such as all or inventory,health; a minus takes one out
- `players` – players with commas between them, or @all
- `of` – @all, or worlds and groups such as world=arena,mine;group=default
- `modes` – game modes with commas between them, or @all
- `--include-groups-worlds`, `-i` – Also what the worlds of the groups have for themselves.
- Permission: `soulworlds.inventories.bulkedit`

### `/worlds inventories bulkedit undo`

Takes back the last change of many players. What they have got since then stays.

- Also: `/worlds inv bulkedit undo`
- Permission: `soulworlds.inventories.bulkedit`

### `/worlds inventories check-group-conflicts`

Shows groups that share the same in the same world.

- Also: `/worlds inv check-group-conflicts`
- Permission: `soulworlds.inventories.checkgroupconflict`

### `/worlds inventories config <setting> [value]`

Shows or sets a setting of inventories.

- Also: `/worlds inv config`
- `setting` – a setting such as messages.prefix
- `value` – a text up to the end of the line
- Permission: `soulworlds.inventories.config`

### `/worlds inventories create-group <name> <worlds> <shares> [--skip-exist-check]`

Makes a group of worlds that share inventories.

- Also: `/worlds inv create-group`
- `name` – a name of letters and digits
- `worlds` – worlds with commas between them; also patterns such as arena_\*, or r= and a regular expression
- `shares` – shares with commas between them, such as all or inventory,health; a minus takes one out
- `--skip-exist-check` – Also worlds that are not there yet.
- Permission: `soulworlds.inventories.creategroup`

### `/worlds inventories delete-group <group>`

Takes a group away.

- Also: `/worlds inv delete-group`
- `group` – the name of a group
- Permission: `soulworlds.inventories.deletegroup`

### `/worlds inventories give <player> <place> [mode] <item> [amount=1]`

Puts new items into the inventory a player has in a world or group.

- Also: `/worlds inv give`
- `player` – the name or UUID of a player
- `place` – a world or group; group= in front means the group
- `mode` – a game mode
- `item` – a text; put it in quotes if it contains spaces
- `amount` – a whole number from 1 to 2304
- Permission: `soulworlds.inventories.give`

### `/worlds inventories info <place>`

Shows what belongs into a world, or what a group shares.

- Also: `/worlds inv info`
- `place` – a world or group; group= in front means the group
- Permission: `soulworlds.inventories.info`

### `/worlds inventories list [number] [--page <page>] [--filter <filter>]`

Lists groups with their worlds and what they share.

- Also: `/worlds inv list`
- `number` – a whole number from 1 to 100000
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.inventories.list`

### `/worlds inventories modify <player> <place> [mode] [--ender-chest]`

Opens what a player has in a world or group, to take items out and put some in.

- Also: `/worlds inv modify`
- `player` – the name or UUID of a player
- `place` – a world or group; group= in front means the group
- `mode` – a game mode
- `--ender-chest`, `-e` – The ender chest instead of the inventory.
- Permission: `soulworlds.inventories.view.modify`

### `/worlds inventories reload`

Reads settings, worlds, groups and texts again.

- Also: `/worlds inv reload`
- Permission: `soulworlds.inventories.reload`

### `/worlds inventories remove-disabled-shares <group> <shares>`

Lets a group care for shares again that it has left alone.

- Also: `/worlds inv remove-disabled-shares`
- `group` – the name of a group
- `shares` – shares with commas between them, such as all or inventory,health; a minus takes one out
- Permission: `soulworlds.inventories.removedisabledshares`

### `/worlds inventories remove-shares <group> <shares>`

Lets each world of a group have more for itself.

- Also: `/worlds inv remove-shares`
- `group` – the name of a group
- `shares` – shares with commas between them, such as all or inventory,health; a minus takes one out
- Permission: `soulworlds.inventories.removeshares`

### `/worlds inventories remove-worlds <group> <worlds>`

Takes worlds out of a group.

- Also: `/worlds inv remove-worlds`
- `group` – the name of a group
- `worlds` – worlds with commas between them; also patterns such as arena_\*, or r= and a regular expression
- Permission: `soulworlds.inventories.removeworlds`

### `/worlds inventories toggle <share>`

Switches an optional share on or off.

- Also: `/worlds inv toggle`
- `share` – an optional share
- Permission: `soulworlds.inventories.toggle`

### `/worlds inventories view <player> <place> [mode] [--ender-chest]`

Shows what a player has in a world or group, also if they are away.

- Also: `/worlds inv view`
- `player` – the name or UUID of a player
- `place` – a world or group; group= in front means the group
- `mode` – a game mode
- `--ender-chest`, `-e` – The ender chest instead of the inventory.
- Permission: `soulworlds.inventories.view`

## Beings

Kinds are `monster`, `animal`, `water_animal`, `water_ambient`, `water_underground_creature`, `ambient`, `axolotl` and `misc`, each with the properties [below](#properties-of-kinds-of-beings).

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds purge-entities [world] [--also-named]`

Removes beings that may not appear in a world.

- `world` – the name, key or alias of a world
- `--also-named` – Also those with a name, tamed ones, and those that carry something of a player.
- Permission: `soulworlds.core.purge`

### `/worlds purge-all-entities [world] [kinds] [--also-named]`

Removes beings of some kinds, or of all.

- `world` – the name, key or alias of a world
- `kinds` – kinds of beings with commas between them
- `--also-named` – Also those with a name, tamed ones, and those that carry something of a player.
- Permission: `soulworlds.core.purgeall`

### `/worlds entity-spawn-config info [world] [--page <page>] [--filter <filter>]`

Shows which beings appear in a world.

- `world` – the name, key or alias of a world
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.entityspawnconfig.info`

### `/worlds entity-spawn-config modify [world] <kind> <action> <property> [value]`

Changes which beings appear in a world.

- `world` – the name, key or alias of a world
- `kind` – a kind of beings, such as monster
- `action` – one of: set, add, remove, reset
- `property` – the name of a property
- `value` – what it shall be; for a list values with commas between them
- Permission: `soulworlds.core.entityspawnconfig.modify`

## Rules of the game and border

The server keeps both itself, so they are not in `worlds.toml`. Rules of the game may be typed by the
names they had before, such as `keepInventory`. A time is a number of ticks, `10s` or `2d`.

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds worldborder add <size> [time] [world]`

Makes the border of a world wider, or narrower with a negative number.

- `size` – a number from -59999968 to 59999968
- `time` – a number of ticks, or 10s, or 2d for days of the game
- `world` – the name, key or alias of a world
- Permission: `soulworlds.core.worldborder`

### `/worlds worldborder center <x> <z> [world]`

Moves the centre of the border of a world.

- `x` – a number from -29999984 to 29999984
- `z` – a number from -29999984 to 29999984
- `world` – the name, key or alias of a world
- Permission: `soulworlds.core.worldborder`

### `/worlds worldborder damage <what> <value> [world]`

Changes what it costs to be outside the border, or how many blocks outside do not hurt.

- `what` – one of: amount, buffer
- `value` – a number from 0 to 1000000000
- `world` – the name, key or alias of a world
- Permission: `soulworlds.core.worldborder`

### `/worlds worldborder get [world]`

Shows the border of a world.

- `world` – the name, key or alias of a world
- Permission: `soulworlds.core.worldborder`

### `/worlds worldborder set <size> [time] [world]`

Sets how wide the border of a world is, at once or within a time.

- `size` – a number from 1 to 59999968
- `time` – a number of ticks, or 10s, or 2d for days of the game
- `world` – the name, key or alias of a world
- Permission: `soulworlds.core.worldborder`

### `/worlds worldborder warning <what> <value> [world]`

Changes when players are warned of the border.

- `what` – one of: distance, time
- `value` – a number of ticks, or 10s, or 2d for days of the game
- `world` – the name, key or alias of a world
- Permission: `soulworlds.core.worldborder`

### `/worlds gamerule list [world] [--page <page>] [--filter <filter>]`

Shows the rules of the game in a world.

- `world` – the name, key or alias of a world
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- `--filter` – Only lines with this in them. (a part of the text, or a regular expression)
- Permission: `soulworlds.core.gamerule.list`

### `/worlds gamerule reset <rule> [worlds]`

Sets a rule of the game to what it is in a new world.

- `rule` – the name of a game rule
- `worlds` – worlds with commas between them, or \* for all that are loaded
- Permission: `soulworlds.core.gamerule.set`

### `/worlds gamerule set <rule> <value> [worlds]`

Changes a rule of the game in one world or several.

- `rule` – the name of a game rule
- `value` – what it shall be
- `worlds` – worlds with commas between them, or \* for all that are loaded
- Permission: `soulworlds.core.gamerule.set`

## Moving over

[Moving over from Multiverse](from-multiverse.md) says what comes and what does not. Everything stands in
`plugins/soulworlds/import-report.txt`.

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds migrate multiverse [folder] [--dry-run]`

Takes over worlds, portals, groups, settings and players of Multiverse.

- `folder` – a text; put it in quotes if it contains spaces
- `--dry-run` – Only shows what would come, and changes nothing.
- Permission: `soulworlds.core.migrate`

### `/worlds inventories playerdata import <world> [folder] [--replace]`

Gives players what they had in this world on another server.

- `world` – the name, key or alias of a world
- `folder` – a text; put it in quotes if it contains spaces
- `--replace` – Sets that players have here give way.
- Permission: `soulworlds.inventories.importplayerdata`

## Administration

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds config <setting> [value]`

Shows a setting of config.toml, or sets it.

- `setting` – a setting such as messages.prefix
- `value` – a text up to the end of the line
- Permission: `soulworlds.core.config`

### `/worlds confirm [number]`

Agrees to what a command has asked.

- `number` – a whole number from 100 to 999
- Permission: `soulworlds.core.confirm`

### `/worlds debug [level]`

Shows what helps to look for a mistake, or sets how much the console is told.

- `level` – a whole number from 0 to 3
- Permission: `soulworlds.core.debug`

### `/worlds help [command] [number] [--page <page>]`

Lists all commands, or explains one.

- `command` – the name of a command
- `number` – a whole number from 1 to 100000
- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- Permission: `soulworlds.help`

### `/worlds reload`

Reads settings, worlds and texts again after changes by hand, and names what is different.

- Permission: `soulworlds.core.reload`

### `/worlds usage [--page <page>]`

Shows for each loaded world how long its ticks take, players, chunks, beings and size, and what keeps it loaded. Also how long SoulWorlds has held up a tick.

- `--page`, `-p` – Another page of the list. (a whole number from 1 to 100000)
- Permission: `soulworlds.core.info`

### `/worlds version`

Shows version and origin of SoulWorlds.

- Permission: `soulworlds.core.version`

## Properties of worlds

`/worlds modify [world] set <property> <value>` changes one, `add` and `remove` change a list, and
`reset` takes the default again. They are in `plugins/soulworlds/worlds.toml`.

| Property | Default | What it does |
|---|---|---|
| `alias` |  | The name players see, with colours such as &a or &#ffaa00. |
| `hidden` | `false` | Whether the world is left out of lists for players and in front of their messages. |
| `gamemode` | `survival` | The game mode everybody gets who arrives. |
| `difficulty` | `@unset` | How hard it is. @unset: as the server says. |
| `pvp` | `true` | Whether players can hurt each other. |
| `allow-flight` | `false` | Whether players may fly in other modes than creative and spectator. |
| `hunger` | `true` | Whether players get hungry. |
| `auto-heal` | `true` | Whether health comes back by itself in peaceful. |
| `allow-weather` | `true` | Whether there is rain, snow and thunder. |
| `allow-advancement-grant` | `true` | Whether advancements can be earned here. |
| `player-limit` | `-1` | How many players may be here at a time. -1: any number. |
| `world-blacklist` |  | Worlds nobody can go to from here. |
| `entryfee-enabled` | `false` | Whether coming here costs something. |
| `entryfee-amount` | `0` | How much of it. |
| `entryfee-currency` | `@economy` | What is paid with: @economy for money, or an item such as minecraft:diamond. |
| `respawn-world` |  | The world somebody comes back in who has died here, by name or key. Empty: the settings decide. |
| `bed-respawn` | `true` | Whether somebody who has died here comes back at their bed. |
| `anchor-respawn` | `true` | Whether somebody who has died here comes back at their respawn anchor. |
| `adjust-spawn` | `true` | Whether an unsafe spawn is moved to the nearest safe place. |
| `portal-form` | `all` | Which of the game's portals can be lit or completed here: all, none, nether or end. |
| `scale` | `@unset` | What one block here is worth on the way through a Nether portal. @unset: 8 in a Nether, 1 elsewhere. |
| `auto-load` | `true` | Whether the world is loaded when the server starts. |
| `unload-empty-after` | `0` | Minutes without players, and without chunks a plugin or an operator holds, until the world is unloaded. Its clocks stand still then, and nothing grows. 0: never. |
| `load-on-visit` | `auto` | Whether somebody who wants to go there loads the world: true, false, or auto for yes if it was unloaded because it was empty. |
| `keep-spawn-in-memory` | `true` | Kept as it is, without effect: the game holds no chunks at the spawn any more. |
| `view-distance` | `0` | How many chunks far players see. 0: as the server says. |
| `simulation-distance` | `0` | How many chunks around players are alive. 0: as the server says. |


## Properties of kinds of beings

`/worlds entity-spawn-config modify [world] <kind> set <property> <value>` changes one.

| Property | Default | What it does |
|---|---|---|
| `spawn` | `true` | Whether beings of this kind may appear. |
| `exceptions` |  | Beings for which the opposite holds, such as minecraft:zombie. |
| `tick-rate` | `@unset` | Ticks from one round in which the game lets some appear to the next. @unset: not touched, @bukkit: the server's number. Without effect for misc. |
| `spawn-limit` | `@unset` | How many of the kind there may be. @unset: not touched, @bukkit: the server's number. Without effect for misc. |


## Properties of portals

`/worlds portals modify [portal] <property> <value>` changes one.

| Property | Default | What it does |
|---|---|---|
| `action-type` | `destination` | What happens to whoever enters: "destination" takes them there, "command" runs a command, "server" sends them to another server behind the same proxy. |
| `action` |  | The destination, the command or the name of the server. Without one nothing happens. A command that begins with console: is run by the console; %player% and %world% stand for the player and their world, and placeholders of other plugins for one word. |
| `check-destination-safety` | `true` | Whether a safe place is looked for at the destination. Only if safe-teleport is on as well. |
| `safe-teleport` | `true` | The same; both have to be on. |
| `teleport-non-players` | `false` | Whether beings and vehicles without players go through as well. The settings teleport-entities and teleport-vehicles say which. |
| `price` | `0` | How much it costs to go through. |
| `currency` | `@economy` | What is paid with: @economy for money, or an item such as minecraft:diamond. |
| `action-success-message` | `@disabled` | What a player is told who has gone through: a text with {player} and {portal}, @disabled for nothing, @default for the usual text, or @@ and a key of the language file. |
| `no-permission-message` | `@default` | The same for whoever may not use it. |
| `owner` |  | Whose portal it is. Only shown. |


## Shares

What belongs to a player, for `/worlds inventories` and `groups.toml`. A minus takes something out of
what stands before it: `all,-experience`. `last_location` does nothing until
`/worlds inventories toggle last_location` switches it on.

| Name | What it holds |
|---|---|
| `all` | everything |
| `stats` | `hit_points`, `max_hit_points`, `remaining_air`, `maximum_air`, `fall_distance`, `fire_ticks`, `food_level`, `saturation`, `exhaustion`, `xp`, `lvl`, `total_xp`, `potion_effects` |
| `inventory` | `inventory_contents`, `off_hand`, `armor_contents`, `ender_chest` |
| `health` | `hit_points`, `max_hit_points`, `remaining_air`, `maximum_air`, `fall_distance`, `fire_ticks` |
| `air` | `remaining_air`, `maximum_air` |
| `hunger` | `food_level`, `saturation`, `exhaustion` |
| `experience` | `xp`, `lvl`, `total_xp` |
| `bed_spawn` | itself |
| `last_location` | itself |

## Placeholders

What other plugins can write into their texts, such as those for chat, tab list or scoreboard. They are
about the world the player is in; with `_` and a name behind it about that world or group:
`%soulworlds_playercount_arena%`. Each is there under the name it has in Multiverse as well, with
`multiverse-core_` in front, and with `multiverse-inventories_` for those of groups.
`api.placeholders` switches all of them off.

| Placeholder | Value |
|---|---|
| `%soulworlds_alias%` | Its alias with colours, or its name |
| `%soulworlds_animalspawn%` | Whether animals may appear |
| `%soulworlds_autoheal%` | Whether players heal by themselves |
| `%soulworlds_blacklist%` | The worlds nobody goes to from here |
| `%soulworlds_currency%` | What the entry fee is paid in |
| `%soulworlds_difficulty%` | The difficulty that is set for it |
| `%soulworlds_entryfee%` | Whether coming in costs something |
| `%soulworlds_environment%` | `normal`, `nether` or `the_end` |
| `%soulworlds_flight%` | Whether players may fly |
| `%soulworlds_gamemode%` | The game mode |
| `%soulworlds_generators%` | The generator, empty for the game's own |
| `%soulworlds_group_name%` | The name of the group |
| `%soulworlds_group_worlds%` | Its worlds |
| `%soulworlds_group_shares%` | What is the same in all of them |
| `%soulworlds_group_players%` | The names of the players in its worlds |
| `%soulworlds_group_playercount%` | How many these are |
| `%soulworlds_hunger%` | Whether players get hungry |
| `%soulworlds_isloaded%` | Whether it is loaded |
| `%soulworlds_key%` | Its key, such as `minecraft:arena` |
| `%soulworlds_meta%` | `meta_<key>`: the text with this key |
| `%soulworlds_monstersspawn%` | Whether monsters may appear |
| `%soulworlds_name%` | Its name |
| `%soulworlds_playercount%` | How many players are in it |
| `%soulworlds_playerlimit%` | How many may be in it, `-1` for any number |
| `%soulworlds_price%` | How much the entry fee is |
| `%soulworlds_pvp%` | Whether players may fight each other |
| `%soulworlds_seed%` | Its seed |
| `%soulworlds_time_12h%` | The time of day as `06:30 PM` |
| `%soulworlds_time_24h%` | The time of day as `18:30` |
| `%soulworlds_time%` | The ticks of this day; `time_<format>`: the time as `HH:mm:ss` or `hh:mm a` say |
| `%soulworlds_type%` | `flat` for a flat world, else `normal` |
| `%soulworlds_weather%` | `clear`, `rain` or `thunder` |
| `%soulworlds_world_groups%` | The groups it is in |

## Permissions

Operators have all of them, nobody else has any.

| Permission | Default | Allows |
|---|---|---|
| `soulworlds.access` | operators | With `.<world>` behind: going to this world, if `world.enforce-access` is on |
| `soulworlds.bypass.gamemode` | operators | With `.<world>` behind: keeping the own game mode there |
| `soulworlds.bypass.joinlocation` | operators | Appearing where one has left the game although there is a `spawn.join-destination` |
| `soulworlds.bypass.playerlimit` | operators | With `.<world>` behind: coming in although the world is full |
| `soulworlds.core.anchor.create` | operators | `/worlds anchor set` |
| `soulworlds.core.anchor.delete` | operators | `/worlds anchor delete` |
| `soulworlds.core.anchor.list` | operators | `/worlds anchor list` |
| `soulworlds.core.check` | operators | `/worlds check` |
| `soulworlds.core.clone` | operators | `/worlds clone` |
| `soulworlds.core.config` | operators | `/worlds config` |
| `soulworlds.core.confirm` | operators | `/worlds confirm` |
| `soulworlds.core.create` | operators | `/worlds create` |
| `soulworlds.core.debug` | operators | `/worlds debug` |
| `soulworlds.core.delete` | operators | `/worlds delete` |
| `soulworlds.core.entityspawnconfig.info` | operators | `/worlds entity-spawn-config info` |
| `soulworlds.core.entityspawnconfig.modify` | operators | `/worlds entity-spawn-config modify` |
| `soulworlds.core.gamerule.list` | operators | `/worlds gamerule list` |
| `soulworlds.core.gamerule.set` | operators | `/worlds gamerule reset`, `/worlds gamerule set` |
| `soulworlds.core.generator` | operators | `/worlds generators` |
| `soulworlds.core.import` | operators | `/worlds import` |
| `soulworlds.core.info` | operators | `/worlds info`, `/worlds usage` |
| `soulworlds.core.list.who` | operators | `/worlds who` |
| `soulworlds.core.list.worlds` | operators | `/worlds list` |
| `soulworlds.core.load` | operators | `/worlds load` |
| `soulworlds.core.meta.info` | operators | `/worlds meta info` |
| `soulworlds.core.meta.modify` | operators | `/worlds meta modify` |
| `soulworlds.core.migrate` | operators | `/worlds migrate multiverse` |
| `soulworlds.core.modify` | operators | `/worlds modify` |
| `soulworlds.core.purge` | operators | `/worlds purge-entities` |
| `soulworlds.core.purgeall` | operators | `/worlds purge-all-entities` |
| `soulworlds.core.purgedeleted` | operators | `/worlds purge-deleted` |
| `soulworlds.core.regen` | operators | `/worlds regen` |
| `soulworlds.core.reload` | operators | `/worlds reload` |
| `soulworlds.core.remove` | operators | `/worlds remove` |
| `soulworlds.core.restore` | operators | `/worlds deleted`, `/worlds restore` |
| `soulworlds.core.spawn.other` | operators | The same for others |
| `soulworlds.core.spawn.self` | operators | `/worlds spawn`, with finer permissions also `.<world>` |
| `soulworlds.core.spawn.set` | operators | `/worlds setspawn` |
| `soulworlds.core.unload` | operators | `/worlds unload` |
| `soulworlds.core.version` | operators | `/worlds version` |
| `soulworlds.core.who.all` | operators | `/worlds whoall` |
| `soulworlds.core.worldborder` | operators | `/worlds worldborder add`, `/worlds worldborder center`, `/worlds worldborder damage`, `/worlds worldborder get`, `/worlds worldborder set`, `/worlds worldborder warning` |
| `soulworlds.exempt` | operators | With `.<world>` behind: paying no entry fee |
| `soulworlds.help` | operators | `/worlds help` |
| `soulworlds.inventories.adddisabledshares` | operators | `/worlds inventories add-disabled-shares` |
| `soulworlds.inventories.addshares` | operators | `/worlds inventories add-shares` |
| `soulworlds.inventories.addworlds` | operators | `/worlds inventories add-worlds` |
| `soulworlds.inventories.bulkedit` | operators | `/worlds inventories bulkedit playerprofile clear`, `/worlds inventories bulkedit playerprofile clone-world-group`, `/worlds inventories bulkedit playerprofile clone-player`, `/worlds inventories bulkedit playerprofile delete`, `/worlds inventories bulkedit undo` |
| `soulworlds.inventories.bypass.group` | operators | With `.<group>` behind: keeping what one carries in the worlds of the group, if `inventories.share-handling.enable-bypass-permissions` is on |
| `soulworlds.inventories.bypass.world` | operators | With `.<world>` behind: the same for one world |
| `soulworlds.inventories.checkgroupconflict` | operators | `/worlds inventories check-group-conflicts` |
| `soulworlds.inventories.config` | operators | `/worlds inventories config` |
| `soulworlds.inventories.creategroup` | operators | `/worlds inventories create-group` |
| `soulworlds.inventories.deletegroup` | operators | `/worlds inventories delete-group` |
| `soulworlds.inventories.give` | operators | `/worlds inventories give` |
| `soulworlds.inventories.importplayerdata` | operators | `/worlds inventories playerdata import` |
| `soulworlds.inventories.info` | operators | `/worlds inventories info` |
| `soulworlds.inventories.list` | operators | `/worlds inventories list` |
| `soulworlds.inventories.reload` | operators | `/worlds inventories reload` |
| `soulworlds.inventories.removedisabledshares` | operators | `/worlds inventories remove-disabled-shares` |
| `soulworlds.inventories.removeshares` | operators | `/worlds inventories remove-shares` |
| `soulworlds.inventories.removeworlds` | operators | `/worlds inventories remove-worlds` |
| `soulworlds.inventories.toggle` | operators | `/worlds inventories toggle` |
| `soulworlds.inventories.view` | operators | `/worlds inventories view` |
| `soulworlds.inventories.view.modify` | operators | `/worlds inventories modify` |
| `soulworlds.netherportals.link` | operators | `/worlds netherportals link` |
| `soulworlds.netherportals.show` | operators | `/worlds netherportals list` |
| `soulworlds.netherportals.unlink` | operators | `/worlds netherportals unlink` |
| `soulworlds.portal.access` | operators | With `.<portal>` behind: using this portal, if `portals.portal-usage.enforce-portal-access` is on |
| `soulworlds.portal.config` | operators | `/worlds portals config` |
| `soulworlds.portal.create` | operators | `/worlds portals create` |
| `soulworlds.portal.debug` | operators | `/worlds portals debug` |
| `soulworlds.portal.exempt` | operators | With `.<portal>` behind: paying nothing for it |
| `soulworlds.portal.fill` | operators | With `.<portal>` behind: filling it with buckets and flint and steel, and emptying it |
| `soulworlds.portal.givewand` | operators | `/worlds portals wand` |
| `soulworlds.portal.info` | operators | `/worlds portals info` |
| `soulworlds.portal.list` | operators | `/worlds portals list` |
| `soulworlds.portal.modify` | operators | `/worlds portals modify` |
| `soulworlds.portal.remove` | operators | `/worlds portals remove` |
| `soulworlds.portal.select` | operators | `/worlds portals select` |
| `soulworlds.teleport.other` | operators | The same as `soulworlds.teleport.self` for others |
| `soulworlds.teleport.other.a` | operators | Sending others to an anchor |
| `soulworlds.teleport.other.ca` | operators | Sending others to a place and having them thrown from there |
| `soulworlds.teleport.other.e` | operators | Sending others to a place |
| `soulworlds.teleport.other.p` | operators | Sending others to a portal |
| `soulworlds.teleport.other.pl` | operators | Sending others to a player |
| `soulworlds.teleport.other.r` | operators | Sending others to a respawn point |
| `soulworlds.teleport.other.w` | operators | Sending others to the spawn of a world |
| `soulworlds.teleport.self` | operators | Only with the kind of the destination behind, as below. As long as `teleport.use-finer-teleport-permissions` is on, the one with the name is needed as well, such as `soulworlds.teleport.self.w.arena`; `soulworlds.teleport.self.w.*` gives all of a kind |
| `soulworlds.teleport.self.a` | operators | Going to an anchor |
| `soulworlds.teleport.self.ca` | operators | Going to a place and being thrown from there |
| `soulworlds.teleport.self.e` | operators | Going to a place |
| `soulworlds.teleport.self.p` | operators | Going to a portal |
| `soulworlds.teleport.self.pl` | operators | Going to a player |
| `soulworlds.teleport.self.r` | operators | Going to a respawn point |
| `soulworlds.teleport.self.w` | operators | `/worlds tp`, Going to the spawn of a world |

## Settings

They are in `plugins/soulworlds/config.toml`.

### `[parts]`

Whole parts of SoulWorlds. One that is off has no commands and costs nothing.

| Setting | Default | What it does |
|---|---|---|
| `netherportals` | `true` | Links between worlds for Nether and End portals. **Counts after a restart.** |
| `portals` | `true` | Boxes in worlds that do something with whoever enters them. **Counts after a restart.** |
| `inventories` | `true` | Inventories, health, experience and more of their own for groups of worlds. **Counts after a restart.** |

### `[commands]`

The names of the commands.

| Setting | Default | What it does |
|---|---|---|
| `short-names` | `true` | Whether /worlds also answers to /wo. A name another plugin has already taken stays with it. **Counts after a restart.** |
| `extra-names` | `[]` | Further names for /worlds, for players who are used to something else, such as ["welten"]. **Counts after a restart.** |

### `[command]`

How commands understand what is typed.

| Setting | Default | What it does |
|---|---|---|
| `resolve-alias-name` | `true` | Whether a world can be named by its alias as well. |
| `simplified-destination-tab-completion` | `false` | Whether only the names of worlds are suggested where a destination is typed, instead of every kind of destination. |
| `confirm-mode` | `"enable"` | Who is asked before something that cannot be taken back: "enable" for everybody, "player_only", "disable_command_blocks" and "disable_console" for all but those, or "disable" for nobody. |
| `use-confirm-otp` | `true` | Whether the answer needs the number of three digits that the question shows. |
| `confirm-timeout` | `30` | How many seconds a question waits for its answer. Unit: s. |

### `[spawn]`

Where players appear who join and who have died.

| Setting | Default | What it does |
|---|---|---|
| `first-spawn-override` | `false` | Whether new players begin at first-spawn-location. |
| `first-spawn-location` | `""` | A destination, such as "arena", "a:hub" or "e:arena:10,64,-3". |
| `enable-join-destination` | `false` | Whether everybody begins at join-destination each time they join. Those with soulworlds.bypass.joinlocation appear where they have left. |
| `join-destination` | `""` | A destination as well. |
| `wait-on-join` | `5` | How many seconds the login waits at most for a world that is being loaded and for a safe place. After that players appear at the spawn of the main world. Unit: s. |
| `default-respawn-in-overworld` | `true` | Whether those who have died in a Nether or an End come back in the world it belongs to by its name. The property respawn-world of the world goes first, and beds and respawn anchors before that. |
| `default-respawn-within-same-world` | `true` | Whether all others come back in the world they have died in. Without it the server decides. |
| `enforce-respawn-at-world-spawn` | `true` | Whether they come back at its spawn even if they have a respawn point there that does not count where they have died. |
| `apply-respawn-radius` | `true` | Whether they come back scattered around the spawn, as far as the game rule respawn_radius says. |

### `[world]`

How worlds become known and are worked on, and who may go there.

| Setting | Default | What it does |
|---|---|---|
| `enforce-access` | `false` | Whether players need soulworlds.access.\<world> to go to a world. |
| `auto-import-default-worlds` | `true` | Whether the main world, its Nether and its End are known from the start. |
| `auto-import-3rd-party-worlds` | `true` | Whether worlds other plugins or the server's own settings load become known by themselves. |
| `auto-import-ignore` | `[]` | Worlds of other plugins that never become known by themselves, by name or key. \* stands for anything, such as ["plot_\*"]. |
| `create-limit-at-once` | `1` | How many worlds are made beside each other. Further ones wait. |
| `most-loaded` | `0` | How many worlds are loaded at most besides the main one, its Nether and its End. If somebody wants to go to a further one, the world goes that is empty the longest. 0: any number. |
| `wait-for-worlds` | `false` | Whether nobody can join until all worlds are loaded that are loaded at the start. Without it the server opens as soon as the main world is there, and the others follow. **Counts after a restart.** |
| `enforce-gamemode` | `true` | Whether players get the game mode of the world they come to. |
| `enforce-flight` | `true` | Whether players can fly in a world only if its property allow-flight says so. Creative and spectator mode always can. |
| `gamemode-and-flight-enforce-delay` | `10` | How many ticks after the arrival both happen. 0: at once. Unit: ticks. |
| `apply-entity-spawn-rate` | `true` | Whether the ticks between two rounds of natural spawning that a world has for a kind of beings are handed to the server. Without it they are left to other plugins. |
| `apply-entity-spawn-limit` | `true` | The same for how many of a kind there may be. |
| `auto-purge-entities` | `false` | Whether beings that may not appear in a world are removed each time it is loaded. |

### `[teleport]`

How players are taken somewhere.

| Setting | Default | What it does |
|---|---|---|
| `use-finer-teleport-permissions` | `true` | Whether the permission for a kind of destination is not enough, and the one for the very destination is needed as well: soulworlds.teleport.self.w and soulworlds.teleport.self.w.arena. |
| `passenger-mode` | `"default"` | What happens to who rides on a player and to what the player rides. "default": what the server does. "dismount_passengers", "dismount_vehicle" and "dismount_all": these get off before. "retain_passengers", "retain_vehicle" and "retain_all": these come along, all others get off. Other players on the same vehicle always get off. |
| `concurrent-teleport-limit` | `50` | How many players one command takes somewhere at most. Unit: players. |
| `teleport-intercept` | `true` | Whether access, player limit, entry fee and blacklist of a world also hold for teleports of other plugins and of the game. |
| `safe-location-horizontal-search-radius` | `3` | How many blocks to each side a safe place is looked for. 0: only right there. Unit: blocks. |
| `safe-location-vertical-search-radius` | `3` | The same up and down. Unit: blocks. |
| `check-exact` | `false` | Whether a safe place is looked for with destinations that name a block (e: and ca:) as well. |
| `wait-at-most` | `20` | How many seconds a journey waits for a world and its chunks before it is given up. Unit: s. |

### `[netherportals]`

Where Nether and End portals lead.

| Setting | Default | What it does |
|---|---|---|
| `handle-end-exit-respawn` | `true` | Whether the portal out of an End leads to the linked world: to the bed or respawn anchor if that is there, else to its spawn. Without it everybody goes where the server sends them. |
| `bounceback` | `true` | Whether players are pushed out of a Nether portal that does not take them anywhere. |
| `teleport-entities` | `true` | Whether beings, things and vehicles go through the portals of linked worlds as well. |
| `send-disabled-portal-message` | `true` | Whether players are told that a portal is switched off. |
| `send-no-destination-message` | `true` | Whether players are told that a portal leads to no world. |
| `end-platform-drop-blocks` | `true` | Whether blocks that give way to the platform in an End drop what they are made of. In the main End the server decides. |

### `[netherportals.portal-auto-link-when.nether]`

What is before and behind the name of a world in that of its Nether. With both empty no names are compared.

| Setting | Default | What it does |
|---|---|---|
| `prefix` | `""` | What the name of the Nether begins with. |
| `suffix` | `"_nether"` | What it ends with. |

### `[netherportals.portal-auto-link-when.end]`

The same for its End.

| Setting | Default | What it does |
|---|---|---|
| `prefix` | `""` | What the name of the End begins with. |
| `suffix` | `"_the_end"` | What it ends with. |

### `[netherportals.portal]`

How the way out of a Nether portal is found.

| Setting | Default | What it does |
|---|---|---|
| `use-custom-portal-search` | `false` | Whether custom-portal-search-radius counts. Without it the game's own numbers do: 16 blocks in a Nether and 128 elsewhere. |
| `custom-portal-search-radius` | `128` | How many blocks around an existing portal is looked for before a new one is built. Unit: blocks. |

### `[portals.portal-creation]`

How portals are made.

| Setting | Default | What it does |
|---|---|---|
| `wand-material` | `"minecraft:wooden_pickaxe"` | With what the two corners are clicked. If SoulEdit is there, its own wand is used. |
| `bucket-filling` | `true` | Whether buckets and flint and steel fill portals, for those with soulworlds.portal.fill.\<portal>. |
| `frame-materials` | `[]` | What the block that is clicked while filling may be, such as ["minecraft:obsidian"]. Empty: anything. |
| `clear-on-remove` | `false` | Whether the purple blocks go when their portal is removed. |
| `ask-above` | `100000` | With more blocks than this a portal is made only after a question, and not filled. Unit: blocks. |

### `[portals.portal-usage]`

What happens in portals.

| Setting | Default | What it does |
|---|---|---|
| `enforce-portal-access` | `true` | Whether players need soulworlds.portal.access.\<portal>. |
| `send-no-permission-messages` | `true` | Whether players are told that they may not use a portal. |
| `portal-cooldown` | `1000` | How many milliseconds after the last portal the next one works. Unit: ms. |
| `portals-default-to-nether` | `false` | Whether a portal that does nothing yet and is filled with purple blocks leads where a Nether portal would lead. |
| `nether-animation` | `true` | Whether the picture of a player sways while a journey through a portal takes its time. |
| `teleport-vehicles` | `false` | Whether vehicles go through portals, with everybody in them. Without players only if the portal has teleport-non-players. Without this setting nothing happens to who rides. |
| `teleport-entities` | `false` | Whether living beings go through portals that have teleport-non-players. |

### `[inventories.share-handling]`

Which of it belongs to whom.

| Setting | Default | What it does |
|---|---|---|
| `enable-bypass-permissions` | `false` | Whether players with soulworlds.inventories.bypass.world.\<world> or soulworlds.inventories.bypass.group.\<group> keep what they carry there. Operators have all permissions. |
| `enable-gamemode-share-handling` | `false` | Whether each game mode has inventories of its own, in every group and world. |
| `default-ungrouped-worlds` | `false` | Whether worlds without a group count to the group default. |
| `use-optionals-for-ungrouped-worlds` | `true` | Whether what stands in active-optional-shares also counts for worlds without a group that shares it. |
| `active-optional-shares` | `[]` | What does nothing until it stands here: "last_location" leads players to where they were last in a world or group. |

### `[inventories.sharables]`

Single shares.

| Setting | Default | What it does |
|---|---|---|
| `reset-last-location-on-death` | `false` | Whether whoever dies in a world has no last location there any more. |
| `apply-last-location-for-all-teleports` | `true` | Whether every journey into a world leads to the last location there. Without it only the destination ll:\<world> does. |

### `[deleted-worlds]`

Worlds that are deleted or made anew are kept for a while, so that /worlds restore can bring them back.

| Setting | Default | What it does |
|---|---|---|
| `keep-for` | `24` | How many hours they are kept. 0: a deleted world is gone at once, and the old state of one that is made anew goes as soon as the new one is there. Unit: h. |
| `at-most` | `20` | How many gigabytes they take together at most. The oldest go first, but the newest never within its first hour. 0: no limit. Unit: GB. |

### `[files]`

Work on the folders of worlds.

| Setting | Default | What it does |
|---|---|---|
| `copy-speed` | `200` | How many megabytes a second are copied at most, so that saving the other worlds is not held up. 0: no limit. A change counts for the next copy of a loaded world, at once for others. Unit: MB/s. |

### `[limits]`

How much SoulWorlds does at a time.

| Setting | Default | What it does |
|---|---|---|
| `tick-time` | `2` | How many milliseconds of a tick work on many beings takes at most. The rest goes on in the next tick. Unit: ms. |

### `[api]`

What other plugins can do with SoulWorlds, as docs/api.md in its repository describes it.

| Setting | Default | What it does |
|---|---|---|
| `enabled` | `true` | Whether other plugins may use the functions of this one, and add things to it. Without them it still answers whether something is allowed, fills in placeholders and tells its events. |
| `denied-plugins` | `[]` | The ids of plugins that may not, each in quotes. |
| `max-open-orders` | `64` | How many orders of one plugin may wait or run at a time. An order is what takes longer than a moment. |
| `log-changes` | `false` | Whether each change another plugin makes is a line in the log. |
| `placeholders` | `true` | Whether placeholders such as %soulworlds_alias% are filled in, for scoreboards and chat plugins. Those that begin with multiverse-core_ and multiverse-inventories_ are as well, as long as no other plugin does it. |

### `[messages]`

| Setting | Default | What it does |
|---|---|---|
| `prefix` | `"SoulWorlds"` | The name in front of messages to players; its colours are in the section "colors". Or a whole beginning with colours of its own, such as "\<gold>Name\</gold> \<gray>:". "": none. |
| `default-language` | `"en_us"` | What players read whose own language has no texts, as its file is called: "de". |

### `[colors]`

The colours of messages. Each is black, dark_blue, dark_green, dark_aqua, dark_red, dark_purple, gold, gray, dark_gray, blue, green, aqua, red, light_purple, yellow, white, any other as "#ffaa00", or "none" for the colour of the text around it. With " bold" behind it the text is bold.

| Setting | Default | What it does |
|---|---|---|
| `text` | `"gray"` | Texts. |
| `hint` | `"gray"` | Hints, and the way out behind a refusal. |
| `value` | `"white"` | Values in texts: numbers, names, places. |
| `heading` | `"white"` | Titles of lists. |
| `name` | `"#e6b04a"` | The name in front of messages, and entries of lists that can be clicked. |
| `command` | `"#e6b04a"` | Commands and words to type or click. |
| `separator` | `"dark_gray"` | What separates parts: the sign behind the name, dots, arrows beside pages. |
| `error` | `"red"` | Refusals and mistakes. The faulty word is underlined as well. |

### `[misc]`

What fits nowhere else.

| Setting | Default | What it does |
|---|---|---|
| `global-debug` | `0` | What the console is told, to look for a mistake. 0: nothing. 1: which worlds change. 2: also which handlers are awake then. 3: also when worlds.toml is written. |

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulworlds-commands reference`.
