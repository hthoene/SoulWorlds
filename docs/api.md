<!-- Written from the code by a test, see its end for how. Do not edit. -->

# The interface of SoulWorlds

What other plugins can do with SoulWorlds, for authors in any language. Plugins in Rust use the crate `soulworlds-api`, whose documentation has an example.

Version 1.0. A plugin listens to the events by their names, calls the functions of the interface `soulworlds` as Soulshale's guide for calls between plugins describes it, and offers a small interface itself to claim worlds. All of it works whichever of the two plugins starts first, and none of it costs anything while nobody listens.

- **Each event has two names,** and a plugin listens to one of them. Those with `-fields` have the fields below, for every language. The others say the same as lines of `key=value`, in which `\n` stands for the end of a line and `\\` for `\`; `from.name` is the key `from-name` there.
- **Only SoulWorlds can publish them.** A plugin can still fire an event with such a name, so look at the source the server names, or subscribe with the flag `GENUINE`. The crate does it.
- **Who listens to the lines comes first.** If one of them cancels `soulworlds:ask`, it is decided, and those who listen to the fields do not hear of it.

## Refusing

`soulworlds:ask` comes before SoulWorlds begins with something, at a time when nothing has changed yet. Whoever cancels it keeps it from happening. The event itself carries no reason, so a listener calls `ask.refuse` with the number of the question while it handles the event; the player then reads "arena does not allow it: …".

- **Silence is consent.** For work on a world SoulWorlds asks beside the tick and waits five seconds at most. If a listener has not come back by then, the console says so and the work begins. So answer at once, from what you know; what takes longer does not belong into this handler.
- **The handler may run on any thread,** and for work on a world its context has no world.
- **Not asked:** what SoulWorlds does by itself (worlds that are loaded at the start, kept worlds whose time is over, work a crash has cut off), what other plugins do with a world, and teleports by others.
- **It is not a promise.** Afterwards the work can still fail. What has happened tells `soulworlds:world`.

### `soulworlds:ask-fields`

Something is about to happen to a world or in it. Cancelling keeps it from happening. The same as `soulworlds:ask`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `what` | a text | not allowed | What: `create`, `import`, `load`, `unload`, `remove`, `clone`, `regenerate`, `delete`, `restore`, `exchange` or `purge` for the world, `property` for one of its values, `travel` for a player who wants to go there, `portal` for one who has entered a portal there. There may be more one day. |
| `ask` | a whole number | not allowed | The number of this question, for `ask.refuse`. |
| `player` | a UUID as text |  | The player who wants it; with `travel` the one who goes, whoever has sent them. `None` for the console. |
| `name` | a text | not allowed | The name of the world. |
| `world` | a text | not allowed | The id of the world. |
| `identity` | a UUID as text |  | Its identity. Missing for a world that does not exist yet, or was never opened. |
| `from` | fields |  | With `clone`: the world that is copied. With `restore` and `exchange`: the kept world, as it was called. With `travel`: the world the player comes from. |
| `from.name` | a text | not allowed | The name players type. |
| `from.world` | a text | not allowed | The id for the server, `minecraft:arena`. |
| `from.identity` | a UUID as text |  | The identity of its folder, which stays the same when the world is renamed, regenerated or deleted and restored. Missing as long as nobody has opened it. |
| `left` | fields |  | With `exchange`: the world that has to go for it. |
| `left.name` | a text | not allowed | The name players type. |
| `left.world` | a text | not allowed | The id for the server, `minecraft:arena`. |
| `left.identity` | a UUID as text |  | The identity of its folder, which stays the same when the world is renamed, regenerated or deleted and restored. Missing as long as nobody has opened it. |
| `back` | a whole number |  | With `restore`, `exchange` and `purge`: the number of the kept world. |
| `was` | a word |  | Why that one was kept. |
| `property` | a text |  | With `property`: its name, as `/worlds modify` knows it, or `meta.<key>`. |
| `value` | a text |  | The value it shall have. `None` if it is to be removed. |
| `portal` | a text |  | With `portal`, and with `travel` through one: its name. |
| `action` | a text |  | With `portal`: what it does, such as `destination` or `command`. |

Words of `was`; later versions may have more:

- `deleted`: Somebody has deleted it.
- `regenerated`: It is how a world was before it got new ground, and has its identity.
- `exchanged`: Another one has taken its place.

### `ask.refuse`

Says why a plugin cancels `soulworlds:ask`. It refuses nothing by itself: cancel the event as well. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `ask` | a whole number | not allowed | The number of the question. |
| `text` | a text | not allowed | The reason, one sentence for whoever wants it, without colours. Only 256 letters are shown. |

Answer: no fields.

## What becomes of worlds

`soulworlds:world` tells what has happened, once it is on the disk.

**Whose data are they?** A plugin that keeps something for places in worlds should remember it by the `identity`, not by the name:

| `change` | What it means for your data |
|---|---|
| `created`, `imported` | A world with its own identity. Under the same name there may have been another one |
| `cloned` | The world has a new identity and the same ground as `from`: copy what belongs to that one |
| `regenerated` | The same identity, but new ground: what is about blocks is wrong now. The old state is `kept` |
| `deleted` | Put the data aside. With `kept` the world can come back with its identity |
| `restored` | The identity is back, perhaps under another name than in `from`. If its identity is another one than that of `from`, it lives on beside the world it was a state of: treat it as a copy |
| `exchanged` | `left` has gone and is `kept`, and this one has taken its name. The same identity in both: the same world in another state |
| `purged`, or `deleted` without `kept` | If `last` is true, no world with this identity is left: its data can go |

- **An event can come twice** if the server has crashed right after the first one. Do the same again without harm: do not copy into a world that has data already.
- **Who writes in the background asks for time:** call `news.wait` with the number in `news` while you handle the event, and `news.done` once your data are on the disk. Until then SoulWorlds keeps the work written down, so after a crash you hear the event again, and nobody can begin something else with this world. After 30 seconds it goes on without you and says so on the console. Who writes within the handler needs neither.
- **A new world can be open for some ticks** before you hear of it.
- **Worlds others load and unload** are told as well, as far as SoulWorlds knows them; those that are loaded at the start, and those that rest while nobody is in them, are not. The server's own events tell of these.

### `soulworlds:world-fields`

Something has become of a world. The same as `soulworlds:world`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `change` | a word | not allowed | What. |
| `player` | a UUID as text |  | The player who has wanted it. `None` for the console and for SoulWorlds itself. |
| `name` | a text | not allowed | The name of the world. |
| `world` | a text | not allowed | Its id. |
| `identity` | a UUID as text |  | Its identity. Missing for one that was never opened. |
| `loaded` | `true` or `false` | not allowed | Whether it is open now. |
| `from` | fields |  | With `cloned`: the world it is a copy of. With `restored` and `exchanged`: the world that has come back, as it was called when it went. |
| `from.name` | a text | not allowed | The name players type. |
| `from.world` | a text | not allowed | The id for the server, `minecraft:arena`. |
| `from.identity` | a UUID as text |  | The identity of its folder, which stays the same when the world is renamed, regenerated or deleted and restored. Missing as long as nobody has opened it. |
| `left` | fields |  | With `exchanged`: the world that had to go. If it has the same identity, it was an older or newer state of the same world. |
| `left.name` | a text | not allowed | The name players type. |
| `left.world` | a text | not allowed | The id for the server, `minecraft:arena`. |
| `left.identity` | a UUID as text |  | The identity of its folder, which stays the same when the world is renamed, regenerated or deleted and restored. Missing as long as nobody has opened it. |
| `kept` | a whole number |  | The number under which the world that has gone is kept, so that it can come back: with `deleted`, `regenerated` and `exchanged`. |
| `back` | a whole number |  | With `restored`, `exchanged` and `purged`: the number the kept world had. |
| `was` | a word |  | Why that one was kept. |
| `last` | `true` or `false` | `false` | With `deleted` and `purged`: whether no world is left with this identity, neither a known nor a kept one. Only then it is time to delete what belonged to it. |
| `news` | a whole number |  | The number for `news.wait` and `news.done`. Missing where nobody is waited for: with worlds others load and unload. |

Words of `change`; later versions may have more:

- `created`: It was made.
- `imported`: It lay in its folder already and is known now.
- `loaded`: It is open.
- `unloaded`: It is closed, and may be opened again.
- `removed`: SoulWorlds does not know it any more. Its folder stays where it is.
- `cloned`: It is a new copy of the world `from`, with an identity of its own.
- `regenerated`: It has new ground, but its old identity: what was built there is gone.
- `deleted`: Somebody has deleted it. With `kept` it can come back.
- `restored`: A world that was kept is there again, perhaps under another name.
- `exchanged`: A world that was kept is there again, in the place of the world `left`.
- `purged`: A world that was kept is gone for good.

Words of `was`; later versions may have more:

- `deleted`: Somebody has deleted it.
- `regenerated`: It is how a world was before it got new ground, and has its identity.
- `exchanged`: Another one has taken its place.

### `news.wait`

Asks for time to follow what `soulworlds:world` tells, while the event is handled. The work counts as unfinished until `news.done`, for 30 seconds at most. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `news` | a whole number | not allowed | The number in the event `soulworlds:world`. |

Answer: no fields.

### `news.done`

Says that this plugin has followed and its data are on the disk. Open: every plugin may call it.

Request:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `news` | a whole number | not allowed | The number in the event `soulworlds:world`. |

Answer: no fields.

## Other events

### `soulworlds:property-fields`

A property of a world has another value. The same as `soulworlds:property`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `property` | a text | not allowed | The property, as `/worlds modify` knows it; `spawning.<kind>.<name>` for those of `/worlds entity-spawn-config`, `meta.<key>` for a text of `/worlds meta`. |
| `player` | a UUID as text |  | The player who has changed it. `None` for the console and for a file that was read again. |
| `name` | a text | not allowed | The name of the world. |
| `world` | a text | not allowed | Its id. |
| `identity` | a UUID as text |  | Its identity. Missing for one that was never opened. |
| `before` | a text |  | The value it had, as one types it. |
| `value` | a text |  | The value it has now. `None` for a text that is gone. |

### `soulworlds:travel-fields`

SoulWorlds has taken a player somewhere: by a command, a portal or a link between worlds. The same as `soulworlds:travel`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. |
| `name` | a text | not allowed | The name of the world they are in now. |
| `world` | a text | not allowed | Its id. |
| `identity` | a UUID as text |  | Its identity. |
| `from` | fields | not allowed | The world they come from, perhaps the same. |
| `from.name` | a text | not allowed | The name players type. |
| `from.world` | a text | not allowed | The id for the server, `minecraft:arena`. |
| `from.identity` | a UUID as text |  | The identity of its folder, which stays the same when the world is renamed, regenerated or deleted and restored. Missing as long as nobody has opened it. |
| `x` | a number | not allowed | Where they have arrived. |
| `y` | a number | not allowed | The height. |
| `z` | a number | not allowed | The third coordinate. |
| `portal` | a text |  | The portal of SoulWorlds they went through. |

### `soulworlds:portal-fields`

A portal of SoulWorlds has done something with a player. The same as `soulworlds:portal`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. |
| `portal` | a text | not allowed | The portal. |
| `action` | a text | not allowed | What it does: `destination`, `command` and so on. With `destination` the player has arrived. |
| `name` | a text | not allowed | The name of the world the portal is in. |
| `world` | a text | not allowed | Its id. |
| `identity` | a UUID as text |  | Its identity. |

### `soulworlds:inventory-fields`

SoulWorlds has put away what a player carried and given them what belongs into the world or game mode they have come to. It cannot be refused: refuse the journey instead. The same as `soulworlds:inventory`, which has lines.

Fields:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `player` | a UUID as text | not allowed | Who. |
| `name` | a text | not allowed | The name of the world they are in. |
| `world` | a text | not allowed | Its id. |
| `identity` | a UUID as text |  | Its identity. |
| `groups` | a list, each a text | not allowed | The groups whose sets they have now. Empty if the world has everything for itself. |

## Worlds of your own

A plugin that makes, loads and deletes worlds by itself says so by offering a small interface: `<its id>:soulworlds`, version 1.0, with the one function below. SoulWorlds finds it, whichever of the two starts first and whichever is loaded anew, and asks once each time. In Rust `claim_worlds` does that.

- **SoulWorlds leaves such worlds alone:** it does not take them in by itself, does not load them at the start, does not list them, and refuses work on them with the name of your plugin. The main world, its Nether and its End cannot be claimed.
- **Inventories:** the worlds belong to the group you name, instead of the one the operator has set.
- **It holds until the server stops,** also when your plugin goes: nobody else shall take its worlds.
- **Two plugins that claim the same world:** the first one counts.
- **The function is open,** so no grant is needed. Only if both plugins are WASM builds SoulWorlds needs one: `/wasm grant soulworlds plugins.call.<plugin>`, and then `/worlds reload`.
- **The operator can shut a plugin out** with `api.denied-plugins`, or all with `api.enabled`.

### `describe`

What the plugin adds. Open: every plugin may call it.

Request: no fields.

Answer:

| Field | Form | If missing | What it says |
|---|---|---|---|
| `worlds` | a list, each fields | `[]` | Worlds it looks after itself, at most 256. |
| `worlds[].worlds` | a text | not allowed | Their name or id; `*` stands for anything: `plot_*`. At most 64 letters. |
| `worlds[].group` | a text |  | The group of SoulWorlds whose inventories count there. Missing: as the operator has set it for these worlds. |

---

Written with `UPDATE_REFERENCE=1 cargo test --package=soulworlds-api reference`.
