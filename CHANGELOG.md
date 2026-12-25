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
- `/worlds list`, `who`, `whoall`, `generators`, `info` and `modify` show worlds, who is in them and
  their properties, and change these. Lists have pages in the chat, are whole on the console and take
  a filter.
- `/worlds tp`, `spawn` and `check` take players to worlds, anchors, exact places, other players and
  respawn points, without a tick that waits for a chunk. `setspawn` and `anchor set`, `list` and
  `delete` name places; anchors are kept in `anchors.toml`.
- Access, blacklist, player limit and entry fee of a world hold for these journeys and, with
  `teleport.teleport-intercept`, for teleports of the game and of other plugins. A fee is taken right
  before the step and goes back if nothing comes of it.
- `/worlds help`, `debug` and `confirm`, with the settings `command.confirm-mode`,
  `command.use-confirm-otp`, `command.confirm-timeout` and `misc.global-debug`.
