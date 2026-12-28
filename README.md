<p align="center">
  <img src="docs/assets/logo.svg" width="112" alt="SoulWorlds logo">
</p>

<h1 align="center">SoulWorlds</h1>

<p align="center">
  <b>Many worlds on one Soulshale server.</b><br>
  Worlds, portals and separate inventories in a native plugin written in Rust. Takes over a server with Multiverse.
</p>

<p align="center">
  <a href="https://github.com/hthoene/SoulWorlds/releases"><img src="https://img.shields.io/github/v/release/hthoene/SoulWorlds?sort=semver&label=release&color=e2ac3f" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Soulshale-newer%20than%200.1.0--beta.41-e2ac3f" alt="Needs a Soulshale newer than 0.1.0-beta.41">
  <img src="https://img.shields.io/badge/Minecraft-26.4.1-62b47a" alt="Minecraft 26.4.1">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="https://soulshale.org"><img src="https://img.shields.io/badge/website-soulshale.org-e2ac3f" alt="Website of Soulshale"></a>
  <a href="docs/reference.md"><img src="https://img.shields.io/badge/docs-in%20this%20repository-e2ac3f" alt="Documentation"></a>
  <a href="https://discord.soulshale.org"><img src="https://img.shields.io/badge/Discord-join-5865f2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#install">Install</a> ·
  <a href="#first-steps">First steps</a> ·
  <a href="#moving-over-from-multiverse">Moving over</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#help">Help</a>
</p>

> [!WARNING]
> **The first version of SoulWorlds is very untested.** No real server has used it so far. It moves and deletes whole worlds and changes what players carry: try it on a copy of your server first.

> **Built with AI.** SoulWorlds is developed with AI. A person decides what is built and what is released, and every change has to pass the automatic checks first.

## What it does

A creative world beside survival, an arena that is made anew every week, a mine with a portal in front of it: SoulWorlds makes and looks after such worlds while everybody plays on. It replaces Multiverse with the subcommands, properties and settings its users know, but is not connected to it.

```text
/worlds delete arena
SoulWorlds » arena is deleted. For 24 hours /worlds restore #1 brings it back; until then it takes 152 KB.
```

- **Worlds come and go while the server runs:** create, import, copy, make anew, unload and delete. Copying and deleting run beside the game.
- **A deleted world can come back** for 24 hours, with its rules, portals and what players had in it. Its name is free at once.
- **Inventories for each group of worlds,** so that nothing from creative ends up in survival. After a crash no item is there twice or lost.
- **Portals** that take players to worlds and places, run a command or lead to another server, and Nether and End portals for each world.
- **Rules for each world:** game mode, difficulty, fighting, hunger, weather, which beings appear, who may enter, for how much and how many.
- **Worlds that rest** while nobody is in them cost nothing, and open again for the next visitor.
- **Regions, plots and edits follow their world** if SoulGuard, SoulPlots and SoulEdit are there: into a copy, away with a deleted one and back.

### Good to know

| What | How it is |
|---|---|
| **A new world has an inventory of its own** | that is so for every world outside the main one. [Groups](docs/for-operators.md#inventories) change it |
| **Copying a loaded world** | takes at most 200 MB a second from the disk, and as long as it goes on that world cannot be unloaded: [a setting](docs/for-operators.md#known-limits) changes the speed |
| **Not there yet** | portals on signs: [the whole list](docs/for-operators.md#known-limits) |
| **Java plugins that need Multiverse** | do not find it with SoulWorlds: [changing over](docs/from-multiverse.md) |
| **WASM** | there is no such package: plugins in the sandbox can neither copy nor delete a world |

## Install

1. Make a backup, and check that the server is a [Soulshale](https://github.com/hthoene/soulshale/releases) newer than 0.1.0-beta.41. An older one says that it lacks a plugin interface and goes on without SoulWorlds.
2. Download `soulworlds.soul` from the [releases](https://github.com/hthoene/SoulWorlds/releases), copy it into `plugins/` and restart the server.

It is built for Linux and macOS (x86_64 and ARM64) and for Windows (x86_64); so far it has only been tried on Linux with x86_64. You can also [build it yourself](docs/building.md).

## First steps

Operators may do everything, everybody else nothing: [permissions for players](docs/for-operators.md#who-may-do-what).

1. **Make a world and go there:**

   ```
   /worlds create build normal --world-type flat
   /worlds tp build
   ```

   `normal` can also be `nether` or `the_end`.
2. **Give it rules:** `/worlds modify build set gamemode creative`, `/worlds modify build set pvp false`. `/worlds info build` shows all of them.
3. **Say where it begins:** stand there and type `/worlds setspawn`.
4. **Share the inventory** with the main world if you want that: `/worlds inventories add-worlds default build`. Without it everybody begins with nothing there, and gets their things back on leaving.
5. **Build a portal:** `/worlds portals wand` gives you a tool. Click one corner of the box with the left button, the other one with the right button, then `/worlds portals create tobuild build`. Players need `soulworlds.portal.access.tobuild`.
6. **Delete it:** `/worlds tp world`, then `/worlds delete build`. You are asked first, and `/worlds restore build` brings it back.

`/worlds help` lists all commands, `/worlds help create` explains one. `/wo` is short for `/worlds`, `/wtp` for `/worlds tp`.

**Settings** are in `plugins/soulworlds/config.toml`, each with its default and what it does. `/worlds config <setting> <value>` changes one, `/worlds reload` reads all files again. To change a text or add a language, put it into `plugins/soulworlds/lang/<language>.json`.

## Moving over from Multiverse

1. Bring the files up to date with Multiverse 5, stop the server and make a backup.
2. Take the `.jar` files of Multiverse out of `plugins/`, leave its folders, and add SoulWorlds.
3. `/worlds migrate multiverse --dry-run` shows what would come over, `/worlds migrate multiverse` does it.

Worlds, portals, links, groups, settings and the inventories of all players come over; the old files are never changed. Permissions have to be renamed by hand. **[Read the guide first](docs/from-multiverse.md):** it says what does not come, and why nobody should play before.

## Documentation

| Page | What is in it |
|---|---|
| [For server operators](docs/for-operators.md) | Worlds, deleted worlds, portals, inventories, permissions, backups, crashes, known limits |
| [Reference](docs/reference.md) | All commands, permissions, properties, placeholders and settings |
| [Changing over from Multiverse](docs/from-multiverse.md) | Step by step, permissions, settings, and what does not come over |
| [For developers](docs/for-developers.md) | What other plugins can hear, refuse, read and claim, with an example |
| [The interface](docs/api.md) | Every event and function with its fields, for any language |
| [Changelog](CHANGELOG.md) | What each version brings |

## More for your server

| | Plugin | What it brings |
|---|---|---|
| <img src="https://raw.githubusercontent.com/hthoene/SoulEdit/main/docs/assets/logo.svg" width="32" alt=""> | [SoulEdit](https://github.com/hthoene/SoulEdit) | World editing: selections, brushes, schematics and undo |
| <img src="https://raw.githubusercontent.com/hthoene/SoulGuard/main/docs/assets/logo.svg" width="32" alt=""> | [SoulGuard](https://github.com/hthoene/SoulGuard) | Region protection: who may build, use and fight where |
| <img src="https://raw.githubusercontent.com/hthoene/SoulPlots/main/docs/assets/logo.svg" width="32" alt=""> | [SoulPlots](https://github.com/hthoene/SoulPlots) | Plots: worlds in which every player gets a place of their own |
| <img src="https://raw.githubusercontent.com/hthoene/SoulMCP/main/docs/assets/logo.svg" width="32" alt=""> | [SoulMCP](https://github.com/hthoene/SoulMCP) | AI agents such as Claude Code and Codex look after your server, on your terms |
| <img src="https://raw.githubusercontent.com/hthoene/SoulPanel/main/docs/assets/logo.svg" width="32" alt=""> | [SoulPanel](https://github.com/hthoene/SoulPanel) | Set up your plugins in the browser: type a command, open the link |

All of them work alone. More plugins: [soulshale.org/plugins](https://soulshale.org/plugins).

## Help

- [Report a problem](https://github.com/hthoene/SoulWorlds/issues) or tell us what is missing
- [Discord](https://discord.soulshale.org): questions and news about Soulshale and its plugins

## Developing SoulWorlds

[Building and changing SoulWorlds](docs/building.md) has the commands, the crates, and how something new is added. The [specification](docs/specification.md) says what every command, property and setting does, the [architecture](docs/architecture.md) how work on worlds is done and what was measured, and the [conventions](docs/CONVENTIONS.md) hold the rules for code, texts and changes.

What all our plugins share comes from [SoulKit](https://github.com/hthoene/SoulKit) as a library.

## Licence

[Apache License 2.0](LICENSE). SoulWorlds is not affiliated with Mojang, Microsoft or Multiverse.
