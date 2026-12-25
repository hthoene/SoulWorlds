<!-- Written from the code by a test, see its end for how. Do not edit. -->

# Reference

Every command, permission and setting of SoulWorlds. How they work together is in the
[specification](specification.md), also what is still to come.

`<name>` has to be typed, `[name]` can be left out.

## Administration

`/worlds` can also be typed as `/soulworlds`, `/wo`.

### `/worlds config <setting> [value]`

Shows a setting of config.toml, or sets it.

- `setting` – a setting such as messages.prefix
- `value` – a text up to the end of the line
- Permission: `soulworlds.core.config`

### `/worlds reload`

Reads settings, worlds and texts again after changes by hand, and names what is different.

- Permission: `soulworlds.core.reload`

### `/worlds version`

Shows version and origin of SoulWorlds.

- Permission: `soulworlds.core.version`

## Permissions

Operators have all of them, nobody else has any.

| Permission | Default | Allows |
|---|---|---|
| `soulworlds.core.config` | operators | `/worlds config` |
| `soulworlds.core.reload` | operators | `/worlds reload` |
| `soulworlds.core.version` | operators | `/worlds version` |

## Settings

They are in `plugins/soulworlds/config.toml`.

### `[commands]`

The names of the commands.

| Setting | Default | What it does |
|---|---|---|
| `short-names` | `true` | Whether /worlds also answers to /wo. A name another plugin has already taken stays with it. Takes effect after a restart. |
| `extra-names` | `[]` | Further names for /worlds, for players who are used to something else, such as ["welten"]. Takes effect after a restart. |

### `[command]`

How commands understand what is typed.

| Setting | Default | What it does |
|---|---|---|
| `resolve-alias-name` | `true` | Whether a world can be named by its alias as well. |

### `[world]`

How worlds become known and are worked on.

| Setting | Default | What it does |
|---|---|---|
| `auto-import-default-worlds` | `true` | Whether the main world, its Nether and its End are known from the start. |
| `auto-import-3rd-party-worlds` | `true` | Whether worlds other plugins or the server's own settings load become known by themselves. |
| `auto-import-ignore` | `[]` | Worlds of other plugins that never become known by themselves, by name or key. \* stands for anything, such as ["plot_\*"]. |
| `create-limit-at-once` | `1` | How many worlds are made beside each other. Further ones wait. |
| `wait-for-worlds` | `false` | Whether nobody can join until all worlds are loaded that are loaded at the start. Without it the server opens as soon as the main world is there, and the others follow. |

### `[messages]`

| Setting | Default | What it does |
|---|---|---|
| `prefix` | `"SoulWorlds"` | The name in front of messages to players; its colours are in the section "colors". Or a whole beginning with colours of its own, such as "\<gold>Name\</gold> \<gray>:". "": none. |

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

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulworlds-commands reference`.
