<p align="center">
  <img src="docs/assets/logo.svg" width="112" alt="SoulWorlds logo">
</p>

<h1 align="center">SoulWorlds</h1>

<p align="center">
  <b>Many worlds on one Soulshale server.</b><br>
  The plan for a native plugin in Rust: worlds, portals and separate inventories, without holding up the game.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/state-begun-lightgrey" alt="State: begun">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-blue" alt="License: Apache 2.0"></a>
</p>

<p align="center">
  <a href="https://soulshale.org"><img src="https://img.shields.io/badge/website-soulshale.org-e2ac3f" alt="Website of Soulshale"></a>
  <a href="docs/specification.md"><img src="https://img.shields.io/badge/docs-in%20this%20repository-e2ac3f" alt="Documentation"></a>
  <a href="https://discord.soulshale.org"><img src="https://img.shields.io/badge/Discord-join-5865f2?logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <a href="#what-it-will-do">What it will do</a> ·
  <a href="#state">State</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#help">Help</a>
</p>

> [!IMPORTANT]
> **SoulWorlds has only just been begun.** This repository holds the specification, the plan and the foundation of the plugin, which cannot do anything with worlds yet. There is nothing to install.

> **Built with AI.** SoulWorlds is planned and developed with AI. A person decides what is built and what is released, and every change has to pass the automatic checks first.

## What it will do

SoulWorlds is meant to replace Multiverse on Soulshale servers, with the subcommands, properties and settings its users know. It is not connected to Multiverse.

- **Worlds:** create, import, load, unload, copy, regenerate and delete them while the server runs.
- **A deleted world can come back:** it is kept for 24 hours, and its name is free at once.
- **Portals** between places and worlds, and links for Nether and End portals.
- **Inventories for each group of worlds,** so that nothing from a creative world ends up in survival.
- **Rules for each world:** game mode, difficulty, what may spawn, who may enter.
- **Moving over** from Multiverse, with worlds, portals, groups and inventories.

The one demand above all others: work on worlds must not hold up the game. [What runs beside the tick and what does not](docs/specification.md#18-nothing-holds-up-the-tick).

## State

| Step | State |
|---|---|
| Specification | written |
| Architecture and order of the work | written |
| A trial of creating, unloading and deleting worlds on Soulshale | done: [what it has shown](docs/architecture.md#16-assumptions-what-the-trial-has-shown-what-is-open) |
| The plugin | begun: the foundation is there, none of the above yet |

Some parts need a newer Soulshale than 0.1.0-beta.39: [which ones](docs/architecture.md#14-limits-of-soulshale-and-what-we-do-until-they-are-gone).

## Documentation

| Page | What is in it |
|---|---|
| [Specification](docs/specification.md) | What every command, property and setting is meant to do, and what differs from Multiverse |
| [Architecture](docs/architecture.md) | How it is to be built, and in which order |
| [Conventions](docs/CONVENTIONS.md) | The rules for code, texts and changes |
| [Building](docs/building.md) | Building, checking and changing it |
| [Changing over from Multiverse](docs/from-multiverse.md) | Step by step, permissions, settings, and what does not come over |
| [Reference](docs/reference.md) | The commands, permissions and settings that are there already |

## More for your server

| | Plugin | What it brings |
|---|---|---|
| <img src="https://raw.githubusercontent.com/hthoene/SoulEdit/main/docs/assets/logo.svg" width="32" alt=""> | [SoulEdit](https://github.com/hthoene/SoulEdit) | World editing: selections, brushes, schematics and undo |
| <img src="https://raw.githubusercontent.com/hthoene/SoulGuard/main/docs/assets/logo.svg" width="32" alt=""> | [SoulGuard](https://github.com/hthoene/SoulGuard) | Region protection: who may build, use and fight where |
| <img src="https://raw.githubusercontent.com/hthoene/SoulPlots/main/docs/assets/logo.svg" width="32" alt=""> | [SoulPlots](https://github.com/hthoene/SoulPlots) | Plots: worlds in which every player gets a place of their own |

All of them work alone and know each other. More plugins: [soulshale.org/plugins](https://soulshale.org/plugins).

## Help

- [Report a problem](https://github.com/hthoene/SoulWorlds/issues) or tell us what is missing
- [Discord](https://discord.soulshale.org): questions and news about Soulshale and its plugins

## Licence

[Apache License 2.0](LICENSE). SoulWorlds is not affiliated with Mojang, Microsoft or Multiverse.
