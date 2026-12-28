# SoulWorlds: architecture plan

Basis: the [behaviour specification](specification.md) ("the specification") with the original as observed in its section 21.2, SoulKit's [design](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md), and the plans of [SoulPlots](https://github.com/hthoene/SoulPlots/blob/main/docs/architecture.md) and [SoulGuard](https://github.com/hthoene/SoulGuard/blob/main/docs/architecture.md). State: 2026-12-25; SoulKit 0.5.1; Soulshale `dev` at `37cba522a`, and at `5d8c6cfdf` for creating, unloading and deleting worlds and for joining. SoulWorlds needs Soulshale 0.1.0-beta.40, which holds the latter; 15.6 says what of it beta.39 lacks. Soulshale's code and documentation were read. What package SW2 had to answer was tried on `dev` at `55dbc7e9d` with a throwaway plugin (branch `trial-of-worlds`); section 16 has the results. Creating, loading and unloading were tried again the same day at `fae5b6ce0`, after Soulshale had changed them. Of the plan itself SW1 has been built, the foundation. Where a figure was measured, the text says so.

**Marks**

| Mark | Meaning |
|---|---|
| **[A]** | Assumption or calculated figure, not measured. Section 16 lists those that matter, with the package that confirms them |
| **[R]** | Read in Soulshale's code or documentation at the commits above, not tried |
| **[M2]** | Measured on beta.38 for SoulPlots, its section 15.3 |
| **[M3]** | Measured or tried in SW2, section 16 |
| **[M4]** | The same at `fae5b6ce0`, section 16.2 |
| **[M5]** | Measured or tried for M1 at `e7ca334e7`, section 16.3 |
| **[O1]** … | Observation of the original, section 21.2 of the specification |
| **T1** … | Targets, section 19.2 of the specification; section 13 says how each is measured |
| **SW1** … | Work packages here; **K5** to **K8** in SoulKit, **G19** in SoulGuard, **PL28** in SoulPlots, **E3** in SoulEdit. Section 15 |

## Contents

0. The plan in twelve sentences
1. Crates and modules
2. What comes from SoulKit, and what is missing there
3. Worlds in memory
4. Work on worlds
5. Deleted worlds and names used again
6. What runs in a tick
7. The player's record: last world, bed, inventories
8. Going somewhere: destinations, access, joining, respawning
9. Portals and links
10. Handlers that rest, parts that are off
11. Files, settings, moving over
12. The interface for other plugins
13. Tests and measurements
14. Limits of Soulshale, and what we do until they are gone
15. Order of the work
16. Assumptions: what the trial has shown, what is open
17. Risks

---

## 0. The plan in twelve sentences

1. Four crates as in our other plugins: a core that decides everything without a server, the commands, a small one for authors of other plugins, and a thin plugin crate that alone knows Soulshale.
2. All worlds with their properties, portals, links and groups form one unchangeable state that is read without a lock and swapped as a whole.
3. A world is recognised by the identity the server keeps in its folder; its name only says where to find it.
4. Everything done to a world is a list of small steps; the server's thread gets only those that have to run there.
5. The intent is on the disk before the first folder moves, and one function says from what lies on the disk which step comes next, in normal operation as after a crash.
6. A folder is taken away and brought back by renaming it; copying and deleting run beside the tick at a limited speed.
7. A deleted world has left its place completely when `delete` answers, so its name is free at once.
8. What belongs to a player stands in the player's own record in the server, in one save with the inventory they carry, and says to which world it belongs.
9. No player ever waits in a tick for a chunk or a world: they stay where they are until the destination is ready.
10. A handler is awake only while a loaded world needs it; a part that is switched off registers none.
11. Where Soulshale does not allow something yet, SoulWorlds says so before it changes anything; there is no detour in our code.
12. After a foundation and a trial, four developers work side by side, each in folders of their own.

---

## 1. Crates and modules

```mermaid
flowchart TD
    plugin["soulworlds (cdylib)<br/>handlers, work on worlds, travel"]
    commands["soulworlds-commands (rlib)<br/>commands, menus, texts"]
    core["soulworlds-core (rlib)<br/>worlds, steps, groups, portals, files, import"]
    kit["soulkit, soulkit-server"]
    api["soulworlds-api (rlib)<br/>what other plugins call"]
    plugin --> api
    plugin --> commands --> core --> kit
    plugin --> kit
```

| Crate | Responsibility | Must not |
|---|---|---|
| `soulworlds-core` | Everything that can be decided without a server: worlds and properties, which step comes next, who may go where, what a player carries where, files, settings, import | know Soulshale, clocks or threads; `unsafe` (`forbid`) |
| `soulworlds-commands` | The commands of the specification, suggestions, menus as data, answers | know Soulshale; `unsafe` (`forbid`) |
| `soulworlds-api` | Requests, answers and events for authors of other plugins (12). Its version is that of the interface | depend on another crate of this repository |
| `soulworlds` | Handlers, carrying out steps, travel, the player's record on the server | hold a rule that could be tested without a server |

The shared protection (`soulkit-protect`) and SoulEdit's engine are **not** needed: SoulWorlds protects nothing and changes no blocks but the platform of the End, which the server builds.

| `soulworlds-core` | Holds |
|---|---|
| `world` | `Entry`: name, key, identity, environment, generator, seed; the list of properties, one file per group of them |
| `view` | `View`: everything a handler asks, ready to read; `Rules` of a loaded world, `Needs`: which handlers they take |
| `name` | names, keys, aliases; which world a text means |
| `work` | one file per operation: its steps, its intent, what comes next after which find on the disk (4) |
| `kept` | deleted worlds: number, `kept.toml`, limits of time and space, what goes with a world |
| `destination` | kinds of destinations, one file each; reading and writing them |
| `access` | who may enter, limit of players, fee |
| `respawn` | the order of section 8.4 of the specification |
| `link` | names and explicit links between worlds, coordinates |
| `portal` | boxes, their table by chunk, properties, actions |
| `group` | groups, shares, conflicts, which set holds where |
| `carried` | the player's record: sets, last places, beds; the change from one set to another as data |
| `store`, `settings` | the files of section 11, the settings of the server |
| `import` | the original's files, one file per add-on |
| `outside` | data of the events, values of the placeholders |

| `soulworlds-commands` | Holds |
|---|---|
| `world`, `kept`, `modify`, `travel`, `being`, `rule`, `list`, `link`, `portal`, `inventory`, `admin` | one folder per section of the specification, one file per subcommand |
| `foreign` | the same commands run by a plugin or a page (12.2) |

| `soulworlds` | Holds |
|---|---|
| `works` | the queue of operations: carries out steps, waits for events, tells progress |
| `folders` | where the folders of worlds and our own lie, on which disk; the calls of K7. Missing in the WASM build |
| `opened` | what a world gets when it is opened or closed: rules, border, distances, limits of beings |
| `rest` | unloading empty worlds, loading for a visit (4.7) |
| `travel` | journeys: chunks, safe place, fee, arrival, on top of K6 |
| `players` | joining, leaving, changing worlds, dying; the only place that writes the player's record |
| `spawns` | where one appears in each loaded world, for those who cannot ask its owner |
| `handler` | one file per topic of 10.1 |
| `needs` | which property, portal or part wakes which handler |
| `offer` | functions, events, placeholders and pages for others |
| `orders` | the work plugins and pages have ordered, and its ends |

---

## 2. What comes from SoulKit, and what is missing there

| What | State | Package |
|---|---|---|
| Commands with suggestions, settings with free sections, writing one value back, messages, colours, safe files, reading YAML, background workers, `Soon` | there | |
| Asking before a command goes on, with a stamp of what was asked | there. **Missing:** a number of three digits to type, and who has to answer at all (`confirm-mode`) | **K5** |
| Handlers that rest (`Wake`) | there, but in the crate of the shared protection. **It moves to `soulkit-server`;** the old place names the new one, so SoulGuard and SoulPlots compile unchanged | **K5** |
| Functions, orders, events for other plugins | there | |
| **Travel that never waits:** request chunks, look for a safe place in memory, go over in one step, a line above the hotbar, give up after a time, a second journey replaces the first | **missing.** SoulPlots has a version of its own (`travel.rs`), which becomes the base and goes over to it | **K6** |
| **Work on folders:** copy with a limit of speed and progress, rename with the same durability as a file, size, delete, all to be stopped at any time; a tree in memory for tests that can be cut off after each step | **missing** | **K7** |
| **Price** in items or money: ask first, take later, never twice | **missing.** SoulPlots' ledger for payments becomes the base for the money | **K8** |

- **Each is needed by a second plugin today** (22.1 of the specification), and none of them knows what a world, plot or region is.
- **The player's record stays here** at first. SoulKit's `PlayerData` is a file per player; ours has to be in one save with the inventory (7.1), and no other plugin needs that yet.
- **The way of a change in SoulKit** is the usual one: package there, new version, SoulWorlds names it.

---

## 3. Worlds in memory

### 3.1 The state

`View` is one unchangeable value behind a pointer that is swapped. It holds:

- all worlds sorted by key, each an `Entry` (what `worlds.toml` keeps) and a `Status`: unloaded and why, opening, open, closing, leaving (closing only because it is empty, so that a visitor gets it back). Key and name are found by searching in halves, since nearly every world is called like its key; the rest and aliases are looked through, which only commands and destinations do. A table for them would cost memory and be built again with every change;
- a table from the server's world number to the entry and its `Rules`: what handlers ask, one bit for each thing a world does not do as the game does. Whoever needs a number or a list as well asks the entry;
- portals by chunk for each loaded world that has any, links, groups worked out to "world → set of each share";
- `Needs`, the topics of handlers the loaded worlds take together (10).

A change (a command, an event, a finished operation) computes a new `View` beside the tick or, for a single property, at once; unchanged parts are shared. The files follow through `Soon` within a second.

- **Reading:** one load of the pointer, one look into a table by number. No lock, no memory from the heap.
- **Cost [measured]** with 1,000 worlds, 500 of them loaded, in counted instructions: whether a rule counts 101, a property of a loaded world 108, both by a look into a table, however many worlds there are; a world by its name 2,200, by its alias 650,000 (about the middle of the list; only commands and destinations ask); changing a property 110,000, nearly all of it for copying the list of worlds.
- **Memory [measured]:** 765 bytes for a world with alias and one text of `meta`, so 1,000 known worlds take 0.77 MB. Worlds share the values of `spawning` until one changes. The rest of T9 is for portals and the names of players' groups.

### 3.2 Identity

The server gives each world a UUID when it is made and keeps it in the world's folder (`data/paper/metadata.dat`, or `uid.dat` in folders of older servers). Plugins read it as `WorldInfo::uid`, those in Java as `getUID` **[R]**. SoulWorlds uses exactly this one, for three reasons: it lies in the folder and therefore moves with it, every plugin can see it without SoulWorlds, and the server refuses two loaded worlds with the same one.

| Operation | Identity |
|---|---|
| create, or import without one | new |
| load, unload, remove, delete, restore | stays |
| regenerate | `data/paper/metadata.dat` alone is put into the new folder before the world is made; the server keeps the identity it finds **[M3]** |
| clone; restore while a world with this identity is there | a random one of ours, written as `uid.dat` before the world is opened. Without a file the server draws one if the folder was loaded by a Soulshale newer than beta.40, which notes that in `level.dat`; else it makes one from the name, the same for every copy that ever had this name. In its copy of a loaded world the server writes one of its own; it is replaced by ours before anybody has seen it, as the last change of the folder, so ours says that the copy is complete (4.2) |
| import of a copy whose original is here | the same |

`worlds.toml` notes the identity last seen. If a world comes up with another one, somebody has exchanged the folder by hand: the entry stays, a line on the console says so, and for players it counts as another world.

**A folder without a UUID that was last loaded by beta.40 or older** gets the UUID of its name **[R]**. Put again and again in the place of a world, it always counts as the same one. SoulWorlds cannot tell that from a world of beta.36, whose data other plugins keep under this UUID, so it draws none itself and the guide for operators says what to do with such a template.

---

## 4. Work on worlds

### 4.1 Steps

Each operation is a list of steps. A step says where it runs:

| Where | What runs there | How |
|---|---|---|
| **B** beside the tick | files, folders, computing | workers of SoulKit's `Background` |
| **G** the server's thread, between ticks | registering, unloading and moving a world, our own state | `scheduler`, one step of at most 2 ms |
| **W** the world's own thread | beings, spawn, players of this world | task on its owner |
| **E** waiting | world opened, players gone, world gone | nothing runs but one look per tick with `World::find` while a world comes or goes; an event or a deadline wakes the operation |

```mermaid
flowchart LR
    ask["command<br/>checks, name reserved"] --> intent["B: intent written,<br/>flushed to disk"]
    intent --> steps["steps B, G, W, E"]
    steps --> table["G: entry, portals, groups;<br/>B: files written"]
    table --> done["B: intent removed"]
    done --> tell["answer, event"]
```

**One function decides what comes next:** `next(intent, found) -> Step`. `found` is what is there: which of the folders named in the intent exist and with which identity, and whether the world is loaded. The running server asks it after each step, the next start asks it after a crash. There is no second way through the code for repairing, and every state between two steps can be tried in a test (13.1).

**All steps run beside the tick,** also those marked **G**: `NewWorld::create`, `World::unload` and `World::delete` can be called from any thread **[R]**. An event only notes what has happened, and a step that waits looks again a tick later. So the tick holds our handlers of events and the players sent on their way, nothing else of an operation. Only the rename of a folder stays in a callback, for the reason in 4.2.

**Bounds:** one heavy operation at a time (create, clone, regenerate, delete, restore; `world.create-limit-at-once` for creating), the rest waits in a queue. Loading, unloading and journeys run beside it. A name in work is reserved: no other operation takes it, journeys there wait.

### 4.2 The operations

| Operation | Steps |
|---|---|
| **Create** | **G** name free; events · **B** place is empty; seed drawn; intent · **G** `NewWorld::create` · **E** `WORLD_INIT`: rules, border and distances before the first chunk; `WORLD_LOAD` · **W** spawn made safe · tables |
| **Import** | **B** look at the folder: environment, version, generator, identity. The folder stays where it is; intent · then as create, with the flag "must exist" |
| **Load** | **B** folder is there and fits (`--skip-folder-check` skips it) · **G** `NewWorld::create`, "must exist" · **E** `WORLD_LOAD` |
| **Unload** | **G** closed for arrivals; players sent on their way · **E** the last one has left · **G** `unload(true)`: the server writes the world while the ticks go on · **E** `World::find` no longer knows it |
| **Remove** | unload; intent · the entry goes to `work/removed/<key>.toml` for a later import; tables |
| **Clone**, loaded | **B** space on the disk and 1 GB more; intent · `World::snapshot`: the server copies the world to its place while it runs on · **E** `WORLD_SNAPSHOT_FINISH` · **B** the files a switch resets go, then the identity is ours · open the copy, naming its generator |
| **Clone**, not loaded, or `UNSUPPORTED` | players out and unload if it is loaded · **B** space on the disk; intent; copy into `work/`, without the files of 4.4 and those a switch resets; flush · **G** renamed to its place · load the copy, naming its generator · source loaded again if it was, players back |
| **Regenerate** | players out · intent · unload · **B** `kept.toml` · **G** folder renamed to `deleted/<n>/world` · **B** new folder with identity, rules and border alone, taken from the old one · create with the seed, and with the old spawn if the seed is the same · tables · players back. If the world does not come: **G** the attempt renamed to `work/going-<k>`, the old folder renamed back; load |
| **Delete** | players out; intent · unload · **B** `kept.toml` written · **G** folder renamed to `deleted/<n>/world` · tables. With `--now` or no time to keep: unload, saving as always, so that a refusal loses nothing; then **B** `World::delete`, which takes the folder away in one step and removes the files beside the tick |
| **Restore** | **G** name free · intent · **B** another identity written if its own is in use · **G** folder renamed to its place · tables from `kept.toml` · load if it was loaded · **B** `deleted/<n>` renamed to `work/going-<k>` |
| **Exchange** | as delete and restore in one intent: unload · both folders renamed, one after the other · load · tables |
| **Purge kept ones** | **G** `deleted/<n>` renamed to `work/going-<k>`, so it is gone from the list in one step; one operation for each |

- **No operation deletes files.** What is not needed any more is renamed to `work/going-<k>`, with a `<k>` nobody else gets, and a sweeper deletes it piece by piece beside the tick, after a restart too. A disk without room for a copy waits for it first.
- **Every folder is moved in one place:** `Step::Shift` in `core/work`, `Run::shift` for the server. Soulshale's `World::move_to` does not go in there: it gives a world another name, and ours go to `deleted/<n>` and back, which is no name and where nobody can open them (limit 15).
- **While the server copies a loaded world** it unloads others only with a save. `Run::turn` holds an unload without one before the world is closed. The copied world itself is taken in the queue, and work on folders waits there anyway. A copy another plugin has asked for we do not know of; then the server refuses the unload with its reason.
- **Players sent out come back** to where they were after an exchange, and after a clone that had to unload the world, to the spawn after a regeneration (`plugin/works/away.rs`), if they are still where they were sent.
- **Progress and end** go to the sender, or to the console if they have left; to other plugins as events (12).
- **Everything that can be refused is checked before the intent is written,** with other plugins asked last. After that an operation ends or is taken back; it does not stop halfway.
- **A world that does not come.** After `create` the server opens it later. If that fails, `WORLD_LOAD_FAILED` names the key and the reason (events 1.80), and `World::find` no longer knows the world **[R]**. Then the attempt is taken back at once, and the answer gives the reason.
- **A world that does not go.** Another plugin, a player who has just come or a backup can stop it after the intent has been written. `WORLD_UNLOAD_FAILED` tells so at once, with the reason, in all three cases **[M3]**. The world is opened for players again and the intent goes. No time limit is needed: until the event or the end the server is still writing, on a slow disk for seconds.
- **Unload, then load:** `create` asked in the same tick as `unload`, or while the world is still being written, waits in the server: the world goes, all its events come, and it opens again **[M4]**. Whoever wants the folder has to wait until `World::find` has forgotten the world (5.3).
- **Moving a folder.** `find`, the look at a running backup and the rename are one callback on the server's thread. A backup starts there too, so none gets in between. This rename is the only exception to "no files in a callback": one call, no data. Flushing follows beside the tick.
- **During a backup** no folder is moved, copied or deleted. It runs from `SERVER_BACKUP_START`, which we hear last so that a refused one does not count, to `SERVER_BACKUP_FINISH`. An operation that has begun waits before such a step and says so.

### 4.3 The intent

`work/<number>.toml`: the operation, names, keys, identities, seed, numbers of the kept worlds, and what the tables have to get at the end. It is written under another name, flushed, renamed, and the folder flushed, before any world or folder is touched.

- **At the start** SoulWorlds reads `work/` before it loads any world. A world named in an intent is not loaded before its operation is over.
- **`wait-for-worlds`:** the plugin starts on the exclusive owner, so `NewWorld::open` opens the worlds one after the other before the server is ready. Without the setting they open beside the tick, two at a time, and whatever somebody asks for comes first.
- **As long as `worlds.toml` cannot be read,** operations wait, those of an intent as well. `/worlds reload` lets them go on after the repair and loads worlds that have been added.
- **Worlds the server loads itself** (`[extra-worlds]`, known by `world_flag::CONFIGURED`) are never deleted or regenerated while they stand there, so none of them can be loaded behind our back.
- **An intent that cannot be read** is put aside with a line on the console. No folder is touched because of it.

### 4.4 Folders

- **Where a world lies** the server tells: `WorldInfo::dimension_dir`, below the server's folder **[R]**. A world of an older server lies in a folder of its own, `<name>/dimensions/…`; there the whole of `<name>/` moves if it holds no second world, otherwise the operation is refused with the reason. Such a world can be opened as a copy under another name, also if its files name the dimension after the old world, as older versions of Soulshale wrote them **[M4]**. **The folders inside keep their names:** with `dimensions/minecraft/<old name>/` renamed as well, the server opens the world without its chunks and makes new ones **[M4]**.
- **Renaming needs the same disk.** `deleted/` and `work/` lie in `plugins/soulworlds/`. If the worlds are on another disk, both lie in `<level-name>/soulworlds/` instead; the console names the place. This is found out once, at the start, by renaming an empty folder. A folder that still cannot be renamed is not copied and not deleted: the operation is taken back, and `--now` is named as the way out.
- **A copy leaves out** `metadata.dat` and `uid.dat` (it gets an identity of its own, 3.2), `session.lock` and `soulshale-unfinished-world`. It names its generator when it is opened, because a folder of an older kind notes it under the old name **[R]**.
- **Copying** goes file by file in pieces of 8 MB with a limit of speed; where the file system can share blocks between files, the system call does it and the copy costs nearly nothing.
- **Windows** does not rename a folder in which another program has a file open. It is tried again for 5 s, then the operation is taken back.
- **After a rename** the two folders above are flushed beside the tick, before the next step, so that it is still true after a loss of power.

### 4.5 After a crash

| It stopped | Found at the start | What happens |
|---|---|---|
| before the intent was there | nothing | nothing was begun |
| creating | intent, folder none, partly or whole | made again with the noted seed; if the generator is missing, the folder is removed and named |
| cloning, while copying | intent, `work/` with part of a copy; or nothing, for the server clears away what it has begun | the copy goes; the console says that it has to be asked for again |
| cloning, after the rename | intent, copy in its place | tables are completed; if the identity is not ours yet, what a switch resets goes first |
| regenerating, before the rename | old folder in its place | the intent goes, nothing has happened |
| regenerating, after it | old one in `deleted/<n>`, place empty or new | goes on; if it cannot be made, the old one goes back. A new one that is whole but does not open stays, unloaded, and so does the old one |
| deleting | folder in one of the two places | goes on from there |
| restoring, exchanging | each folder in exactly one of two places; its identity tells which it is. In an exchange after a regeneration both have the same, and the order of the renames tells it | goes on from there |
| after the folders, before the tables | intent with everything the tables need | tables are completed; doing it twice changes nothing |

**Why a crash cannot bring old chunks back.** Once `World::find` no longer knows an unloaded world, no record of it is left in the server's journal of open writes, its lock is released, and nothing touches the folder again. Soulshale's `docs/worlds.md` names this as the moment from which a plugin may move or remove it; `WORLD_UNLOAD` comes too early **[R]**. So a moved folder stays as it is, and a new world of this name does not get writes of the old one. Tried five times with a server killed right after the rename **[M3]**; a loss of power was not.

### 4.6 A deadline for people, not for data

A player who cannot leave (loading screen, dead) stops an unload after 10 seconds with their name; nothing has been written by then. From the moment the intent is on the disk nobody inside is left, because the world is closed first.

### 4.7 Worlds that come and go by themselves

`rest` keeps an entry for each loaded world with `unload-empty-after`: since when it is empty. It is told by players who come and go, not by a timer over all worlds; one task waits for the earliest end, and without such a world there is none.

```mermaid
flowchart LR
  L["somebody leaves"] --> A["one alarm, for the first end"] --> D["core/rest: what is to be done"]
  V["visit"] --> D
  D --> O["load"] --> G["they may go"]
  D --> C["loaded chunks?"] --> U["unload"]
```

- **`core/rest` decides, `plugin/rest` has the clock.** The core gets the time and who is where, and says what to load, what to close and whom to answer; so it is tested without a server.
- **Not empty:** players inside, chunks still loaded, a backup, other work on the world, and a **hold**. Whoever is on the way, joining or lying dead has one; it lets go of the world when it is dropped, so that no way out can forget it. A login that breaks off lets go at once (`PLAYER_CONNECTION_CLOSE`), unless another one of the same player goes on; 5 minutes are the most in any case.
- **Loaded chunks are counted, not tickets:** the server lets go of a chunk nobody needs within seconds, so what is left is needed by somebody. `World::chunk_holds` says by whom, for the console and `/worlds usage`.
- **A visit** asks `rest` for the world and gets it when it is loaded. All who wait share one loading.
- **Somebody comes while a world goes:** before the unload touches the world it asks once more whether anybody needs it, and stops. After that the world goes, saved, and is opened again.
- **One world goes at a time;** one that had to stay is tried again after 1 minute, doubled up to 16.
- **`most-loaded`** counts loaded worlds and those being loaded. A visitor above it waits until the world empty the longest has gone.

---

## 5. Deleted worlds and names used again

### 5.1 What lies where

```
plugins/soulworlds/deleted/
  last                 the number given last
  17/
    kept.toml          written before the folder comes
    world/             the world's folder, as it was
```

`kept.toml` holds the number, the reason (`deleted`, `regenerated`, `exchanged`), former name and key, identity, environment, time, size, whether it was loaded, the entry with all properties, game rules, border, time and weather, and what belongs to it: portals in it and its link (`core/belongings.rs`), also the groups that name it. A folder without `kept.toml`, or one that cannot be read, is listed with what is known and never deleted by time; `restore` brings the folder back with default properties, `purge-deleted` removes it.

- **Limits** (`keep-for`, `at-most`) are looked at after each deletion and by one task for the next end, not regularly.
- **`last` only grows,** also when `deleted/` is empty, so an old click in the chat can never mean another world.

### 5.2 Why nothing of the old world reaches the new one

| Where something could remain | What we do |
|---|---|
| The world's folder | moved as a whole; the new one begins in an empty place |
| The server's memory of the name | a new world gets new game rules, time, weather, records and identity **[R]**; handles to the old world are invalid |
| What `/trim` keeps for undoing | lies in the server's folder `trim/` under the world's name. `World::delete` takes it along, our move into `deleted/` does not: limit 15 |
| Our tables | entry, portals and links go into `kept.toml` in the same change of `View` in which the folder has left |
| Players' data | carry the identity: last world, last places, beds, sets of worlds without a group (7) |
| The server's own data of a player: place and respawn point | compared with the record on joining, dying and travelling (8.3, 8.4) |
| Other plugins | the events name both identities; G19, PL28 and E3 make ours follow them |
| Texts that name the world | stay on purpose, as in the original; `create` lists them |

### 5.3 The same name in the same run

Once the folder has left its place, Soulshale takes the name again at once, also for a world of another environment, and it uses the places of unloaded worlds for others **[R]**. So `create`, `clone`, `import` and `restore` under the name of a deleted world need no restart and no check of their own.

- **While the old world is still going,** `create` would bring that one back (4.2). The name is reserved until the operation has ended (4.1).
- **Capitals:** SoulWorlds always hands the server the key in lower case and keeps capitals for display only.
- **At most 1,024 worlds are loaded at the same time,** the main world's dimensions included. One more is refused with the reason.

### 5.4 Counting what will be lost

The question before `delete` names players with a bed or last position there. Their data are read beside the tick for at most two seconds, newest players first; then the answer is "at least N". Nothing is kept from it. Players in the game are counted from their records.

---

## 6. What runs in a tick

Target: **at most 5 ms at a stretch on the server's thread,** SoulWorlds and Soulshale together, and 2 ms per tick for our own work (`limits.tick-time`).

| Operation | In the tick, ours **[A]** | In the tick, Soulshale's | Target kept? |
|---|---|---|---|
| Create | reserve, 0.1 ms; rules at `WORLD_INIT`, 0.2 ms | call 0.8 ms **[M4]**. The longest tick is 0.1 to 1.1 ms longer than without it **[M5]** | yes |
| Load | 0.2 ms | call 0.5 ms. In later ticks computing 1.5 ms, at most 5.3 ms **[M4]** | yes |
| Unload with saving | 0.1 ms | computing 1.4 ms, 2.8 ms after a visit, at most 5.9 ms; no waiting for the disk, however slow it is **[M4]** | yes |
| Unload without saving (`--now`) | 0.1 ms | computing 1.0 ms, at most 2.3 ms **[M4]** | yes |
| Delete for good | 0.1 ms | 0.8 ms **[M3]** | yes |
| Clone, delete, restore | 0.1 ms each for the tables, 0.15 ms for a rename **[M3]** | their unloading and loading | as these |
| Regenerate | 0.3 ms | unload and create, in different ticks | yes, as these |
| Purge kept ones, sizes, counting | none | none | nothing |
| Change of inventories | below 0.1 ms per player (T7) | reading and writing all 73 slots in one call each | yes, one after the other; a single one with cold caches takes more (16.9) |
| Arrival | 0.02 ms per player | the server's own step from world to world | |
| Beings, `purge-*` | at most 2 ms per tick, the rest in the next | removing | |

**Creating and loading.** The generator, the search for the spawn and the first chunks are made beside the tick. The names of all block states, which the server put together and compressed anew in the tick for each new world until `65939923e`, are now written beside it as well **[M5]**. The call can be made from another thread; that saves the tick its own 0.5 to 0.8 ms.

**Unloading.** The server takes one consistent state of all worlds and players at the end of a tick and takes the world out in the same moment. A thread of its own writes the world while the ticks go on; in a later tick the server frees what is left of it. How long that takes depends on the disk: 0.1 to 0.3 s, with 30 ms for each sync 0.8 to 4 s, more with many players, whose data are part of the state. Only then does `World::find` forget the world.

**What follows.** Creating, loading, unloading and with them worlds that come and go by themselves do not hold up the server. **The promise "never holds up the server" holds without exception from beta.40 on.** What is left in the tick is the player's own step into the world with its first chunks: 6 to 11 ms more in the tick of an arrival **[M5]**, the server's part of every change of world.

- **Lint:** calls that wait (`load_chunk`, `save_now`, `save_live`, `respawn_position`, `std::fs`) are allowed only in named files, as in our other plugins.

---

## 7. The player's record: last world, bed, inventories

### 7.1 Where it is kept

One value of persistent data on the player. The server saves it in the player's own file together with the inventory, position and respawn point, in one go, and with the chunks the player exchanged something with **[R]**. No file of ours is involved, so a crash gives back an earlier state in which everything fits.

```
version 1, then fields of [number, length, bytes]:
  1 at       identity and name of the world the player is in
  2 bed      identity and name of the world the respawn point is in, and the point itself
  3 beds     the same, once for each respawn point set aside
  4 places   identity and name of a world, last place there; once for each world
  5 wears    whose sets the player carries, each with its shares: group or world, and the game mode if
             modes are separate
  6 set      owner and game mode, then shares by number, each packed; once for each set
  7 last     where the player was last in a world or group that remembers it; once for each
  8 done     number of the last change for many players that was applied (7.5)
  9 before   what such a change replaced, for 24 hours; once for each
 11 owed     items on their way to another player: number, player, slot, items; once for each (7.7)
 12 got      the last 1,024 numbers of items that have come
```

- **Fields a version does not know stay as they are,** and so do bytes behind what it knows of one. Only what breaks that needs version 2.
- **At most 64** beds and 64 places; the oldest goes first.
- **`at` and `bed` are always kept,** sets only while the part `inventories` is on. Both together take about 120 bytes.
- **Owner** is the number of a group, never its name, or the identity of a world without a group. So a new world with an old name has no set, and a restored one finds its own.
- **In a set** items that found no room, or that the server does not know, have a number of their own beside the shares (127), and a share that cannot be read has its number plus 128.
- **Read when it is needed:** the record is bytes in the player's data. A change reads it, takes the sets apart once and writes it once.
- **An item is stored in the game's own format** with the data version of the server; the SDK reads items of older versions **[R]**.
- **A record that cannot be read** is copied under a second key (`record-damaged-1`, never over an earlier one) before anything is written, and named on the console. The player keeps what they carry.
- **A share that cannot be read** stays as it is; the player gets an empty one and playing on does not replace it.

### 7.2 The change

In `PLAYER_CHANGE_WORLD`, on the thread of the world the player arrives in, before anybody else sees them there:

1. `carried::dress` in the core compares what `wears` says with what this world wants, share by share. Nothing differs: only `at` is written. This is the case within a group.
2. **Pointer and crafting grid are taken off first, then an open menu is closed.** The other way round the server would drop what has no room. What the menu gives back is in the inventory then; the rest is put beside it, and what does not fit is kept with the set that is put away.
3. What differs is read, packed and put into a new record; the other set is unpacked.
4. **The record is noted, then the player is written:** `wears`, `at` and the sets in one value, then slots, effects, numbers, the respawn point. If the server refuses something, both are put back as they were and the console is told. Then game mode and flight.

No other plugin, tick or save can come between 1 and 4: all of it is one callback on the world's thread. The same function runs for a change of game mode, on respawning in another world, and on joining. Whoever is dead is left alone until they are back.

**The core knows no server:** `carried::dress` works on a `Body`, which `plugin/players/outfit` is on a server and a list is in the tests.

### 7.3 On joining

1. **On the login's own thread** (`PLAYER_PRE_LOGIN`, may wait): the saved data are read; the record says which world is meant by `at`. If it is another one than the world of this name today, or not loaded, 8.3 decides about the place. It waits, at most ten seconds, while somebody changes these data from outside (7.7).
2. **`PLAYER_SPAWN_LOCATION`** gets the place found. Without one the server's own choice stays.
3. **On arrival** changes for everybody are applied that the player has not had yet (7.5), on their owner. Then `wears` is compared with what this world wants; if it differs, 7.2 runs. The world a player stands in is never taken as proof of what they carry.

### 7.4 Beds

The server keeps one respawn point per player: world by name, place. We keep whose world it was:

- **`bed` is compared with the server's point** (`carried::settle`) after each `PLAYER_SPAWN_CHANGE`, on joining and on leaving, because a plugin that sets the point itself causes no event. A point at another block than the noted one is new and belongs to the world of that name now.
- **A world is gone:** nothing has to be done. The server does not use a point in a world that is not loaded, and keeps it.
- **Another world has its name:** the point moves to `beds` and the server's is cleared; for players in the game as soon as the world opens (`WORLD_LOAD`), for others at the next login. Until then `core/respawn` does not take it for theirs.
- **It is back:** the respawn point comes back in the same way, under the name the world has now, unless the player has got a newer one. Then the older one is let go.
- **Players from the time before SoulWorlds** have no `bed` and `at`. If a world was made after the player's last visit (`made` in `worlds.toml`), they do not appear in it.
- A respawn point is read from the player's data (0.1 ms) and written with `merge_nbt`, `{respawn:{}}` clears it **[M3]**. When a world opens, it is read only for players whose record has something to do with it.
- With groups that have beds of their own (`bed_spawn`), the point is a share like others and goes with the set.

### 7.5 Changes for everybody

`bulkedit … @all`, a world that leaves a group, and the import are not done for 50,000 players at once. They get a number and are noted in `inventories/changes.toml`. Each player's record says up to which number it is done; the rest is applied when they join, before anything else happens to what they carry, or at once for players in the game, ten at a time. On their owner and not on the login's thread, because only there it is one step with the server's own data; one number is compared if there is nothing to do.

- **Undo** within 24 hours marks the number as taken back: who has not been here has nothing to undo, for others `before` is put back.
- **Players named in the command** are changed at once, also those who are away (7.7). The change is written down first, and marked as done only when the last record is on the disk. Until then the next start does it once more, which changes nothing for whoever has it.
- **A world that leaves a group** gets a copy, noted before the group changes. `bulkedit undo` does not offer such a copy: it belongs to the group.
- **A set of one game mode that is emptied** keeps an empty entry for each share, if there is a set from before game modes had their own. Else that one would be taken for it.
- **A note has no end,** because somebody may come back after years. A later one replaces an earlier one it makes meaningless (a set emptied twice); each takes about 100 bytes.

### 7.6 Crash and size

| It stopped | Afterwards |
|---|---|
| during a change | the file has the state before; the player stands in the old world with the old set |
| after it, before the server saved | the same |
| after saving | the new state as a whole |

- Things put into a chest before the change and the chest itself are saved together by the server; that is the reason for 7.1.
- **Size [M3]:** a set of 41 ordinary stacks has 1.8 KB, 41 items with name, lore and enchantments 13.5 KB; empty sets take nothing. The server compresses the player's file: with 20 sets it grew from 1.7 to 3.0 KB, or from 2.1 to 8.5 KB with decorated items. The sets of the trial were alike, real ones compress less.
- **Time:** a change takes 0.02 to 0.05 ms for ordinary items and 0.06 to 0.08 ms for 41 decorated ones both ways (16.9), whatever the number of sets. Reading decorated items from their stored form alone takes 0.17 ms and writing them down 0.07 ms **[SW13]**; so `plugin/players/closet` keeps both, the server's handle and the stored form, for as long as somebody is in the game. What is put away is found by the server's stamp of it, which has a secret key that nobody can aim at, what is put on by its stored form. Nothing depends on it: what is not there is read or written once more.
- **Beside the tick:** the sets of somebody who logs in are unpacked on the login's thread, and what they join with is written down on another one, so that the first change is as fast as the others.
- **In memory [counted]:** at most 640 entries for a player, and 30,000 for all together, of about a million handles the server gives a plugin. Plain items need none.
- 20 sets make a save 0.1 ms longer at most **[M3]**. `save_live` waits for the disk, up to 390 ms, so nothing in a tick calls it.

### 7.7 From outside

`plugin/players/reach` does something with the sets of a player, wherever they are: on their owner if they are in the game, else beside the tick with `saved_data` and `save_data`. Between reading and writing nobody can join, because a login waits (7.3), and the server refuses saved data for somebody who is in the game. Who joins or leaves on the way is asked for again.

The core sees both as a `Body` (7.2); `plugin/players/saved` is the one of the saved data. Everything is made in memory and handed over in one call.

**An item that goes from one player to another** is in the record of one of the two at each moment:

```mermaid
flowchart LR
    out["giver: item out, owed under a number"] --> disk1["on the disk"]
    disk1 --> in["taker: item in, number noted"] --> disk2["on the disk"]
    disk2 --> over["giver: owes nothing"]
```

- Between two who are in the game nothing has to wait for the disk: the server saves both in one go.
- Whatever is cut off is done again, and the number says whether it was done already. `inventories/on-the-way.txt` names who may owe something, so that it goes on after a crash.
- At most 500 items are on their way at a time.

---

## 8. Going somewhere: destinations, access, joining, respawning

### 8.1 A journey

```mermaid
sequenceDiagram
    participant C as command, portal, link
    participant T as travel
    participant R as rest
    participant W as target world
    C->>T: player, destination
    T->>T: rights, limit, fee: refused at once
    T->>R: world needed?
    R-->>T: loaded
    T->>W: request chunks
    W-->>T: there, held
    T->>W: safe place in memory
    T->>T: still the same journey? fee taken
    T->>W: the player goes over
    W->>W: inventories, game mode, message
```

- K6 does everything from the request to the step; SoulWorlds gives it the place, the check before and what happens after.
- **Player limit:** places are reserved for those on their way, so two journeys do not take the last one.
- **Fee:** looked at when asked, taken in the last step before the player goes over, given back if the server refuses the step. Money goes through K8 and may take a moment; the player waits where they are.
- **Teleports of others** (`teleport-intercept`) are checked in `PLAYER_TELEPORT`, which can be refused; a payment cannot be waited for there, so with a fee in money the teleport is refused and goes on as a journey of ours to the same place **[A]**.
- **Last location** (specification 14.5) is found from the record before the journey, so there is one journey.

### 8.2 Kinds of destinations

One file per kind in `core/destination`: how it is read and written, its suggestions, its permission, whether a safe place is looked for. `resolve` gives a world and a place, or "not now" with the reason. Commands, portals, signs and settings use the same.

### 8.3 Joining

| `at` says | Then |
|---|---|
| the world of this name today, loaded | nothing to do |
| the same, not loaded | if it may load for a visit: loaded, the login waits up to `spawn.wait-on-join`; otherwise as below |
| another one: the world was deleted, a new one has its name; or there is none | join destination or spawn of the main world. The place is kept as last position under the old identity |
| nothing (never here) | the rule for players from before (7.4) |

Soulshale itself puts somebody whose world is not loaded at the main world's spawn, and `PLAYER_SPAWN_LOCATION` names that world (`not_loaded`, `saved_dimension`) **[R]**. So we add only loading for a visit, the join destination and the last position, whose coordinates come from the data read in 7.3. A new world under the old name counts as loaded for the server: only `at` tells the two apart.

How it is done (`plugin/players/joining`): all of it on the login's thread in `PLAYER_PRE_LOGIN`: read, wait for a world that is opening or due at the start, find a safe place in chunks requested for it. Everything together ends after `spawn.wait-on-join`, because the server has four such threads. The answer is kept until `PLAYER_SPAWN_LOCATION`, which only sets it, and counts only if the server's saved world is still the same. `at`, the kept place and the bed are written in `PLAYER_JOIN`.

### 8.4 Respawning

`PLAYER_RESPAWN_LOCATION` gives what the server found: bed, anchor or neither, and lets us change the place to another loaded world **[R]**. `core/respawn` computes the order of the specification from that and the state; if the world of the death does not allow beds, or the target is not loaded, the next rule counts. A respawn never waits: the place is looked for in `PLAYER_DEATH`, around the spawn or scattered by `respawn_radius`, and if there is none yet, the spawn itself has to do. Where the server would do the same by itself, it does.

The spawns of all loaded worlds are kept in one table (`spawns`), because only the owner of a world knows its spawn: written when a world opens and in `SPAWN_CHANGE`, read by joining, respawning and things in End portals.

---

## 9. Portals and links

### 9.1 Portals

- **The table:** per loaded world, chunk → the portals that touch it. Most steps end at "this chunk has none". Boxes of more than 1,024 chunks are kept in a list of their own beside it, so one huge portal does not fill the table.
- **A step:** `PLAYERS_MOVED` brings all steps of a world and tick in one call. Only when the block under the feet has changed, the handler asks the table, then the boxes; entering once, not while standing inside. Of longer steps the way between is looked at every half block, and the table once for each chunk on it. T8: 100 ns per player and tick. Who rides comes with `PLAYERS_CARRIED`, whose handler rests without `teleport-vehicles`.
- **What it does** goes through the journeys of 8.1: `Toll` adds the portal's price, its message and the swaying picture, `Seats` those who come along. Their places are taken before the vehicle sets out.
- **Changing worlds within our own call:** a vehicle with players changes the world while our task runs, so the handlers of `PLAYER_TELEPORT` and `PLAYER_CHANGE_WORLD` are `nested`. Otherwise the server would drop these events, and who rides would not get the game mode of the world.
- **A click on a frame, buckets, fire:** handlers awake only while a loaded world has a portal that may be filled. The filling stands in `portals.toml`, so that the handlers which keep it there are awake before its blocks are. Blocks are set by sections within `limits.tick-time`.
- **Purple blocks without a frame** go when a block beside them changes its shape. The server fires one `BLOCK_PHYSICS` for the changed block, which stands for all around it; it is refused only right above, below and beside such a portal.
- **Beings and vehicles:** they send no event when they enter a block. While a portal takes them, its box is looked at every 5 ticks, at most 16 of them go at once, and who has just come out of one rests for 2 s.
- **Actions** (`destination`, `command`, `server`) are one file each; extensions of other plugins add more (12.4).
- **SoulEdit's selection** comes from its placeholder and event; without SoulEdit the wand is ours. Its handler rests until somebody asks for the wand.

### 9.2 Nether and End

`ENTITY_PORTAL` tells who goes where and takes another world as target **[R]**. The link gives the world, `core/link` the coordinates; searching and building the other portal stays with the server.

- **May they:** access, limit and what they have are looked at before the way out is looked for, so nobody who may not go gets a portal built. Through a Nether portal the fee is taken as with every teleport of others: `PLAYER_TELEPORT` comes once the way out is known, and the rest is a journey.
- **Through an End portal** the server sends no `PLAYER_TELEPORT` and builds no platform in other worlds. Whoever pays nothing goes with the server at once, or they would fall through the portal while the End is loaded, and the platform is built in the event of their arrival, before they fall. Whoever pays, and whoever arrives at a spawn or a bed, goes as a journey.
- **Target opening:** the event is refused, and as soon as the world is open the portal cooldown of those inside is taken away, so that the server tries again. **Not loaded:** the same, after `rest` was asked for the world, if the player may go there.
- **Not taken at once** by an End portal, whether waiting or refused: `travel/beside` puts them on the nearest safe ground beside the portal, still in its event and only on loaded blocks. The journey goes on from there. Nothing has to be undone, so it also holds when it fails, the target closes, or the player leaves the server. The portal's cooldown ends with it, or whoever walks in again at once would fall. Without safe ground within 16 blocks they stay where they are.
- **Beings and things** cannot wait for a world to name its spawn. So it is asked for when the world opens, and again after each of them.
- **Leaving the End** without a link is a respawn and goes through 8.4.
- **Nobody notices a server without a second Nether:** the handler rests while no loaded world has a link that differs from what the server does itself.

---

## 10. Handlers that rest, parts that are off

### 10.1 Which handler wakes for what

| Topic | Events | Awake while |
|---|---|---|
| worlds | WORLD_INIT, WORLD_LOAD, WORLD_UNLOAD | always; rare |
| players | PLAYER_PRE_LOGIN, PLAYER_SPAWN_LOCATION, PLAYER_JOIN, PLAYER_LEAVE, PLAYER_CHANGE_WORLD, SPAWN_CHANGE | always; rare |
| respawning | PLAYER_DEATH, PLAYER_RESPAWN_LOCATION, PLAYER_RESPAWN, PLAYER_SPAWN_CHANGE | always; rare |
| teleports | PLAYER_TELEPORT | `teleport-intercept` is on and access, a limit, a fee or a blacklist is in force somewhere |
| hunger, healing | food, ENTITY_REGAIN_HEALTH | a loaded world forbids it |
| fighting | damage between players | a loaded world has `pvp` off |
| weather | WEATHER_CHANGE | a loaded world forbids it |
| beings | PRE_CREATURE_SPAWN, ENTITY_SPAWN | a loaded world has exceptions or forbids a kind |
| advancements | PLAYER_ADVANCEMENT_CRITERION | a loaded world forbids them |
| lighting portals | PORTAL_CREATE | a loaded world limits `portal-form` |
| links | ENTITY_PORTAL, ENTITY_PORTAL_EXIT, PLAYER_CHANGE_WORLD | a loaded world has a portal the server alone would treat otherwise (9.2) |
| portals | PLAYERS_MOVED, ENTITY_PORTAL | a loaded world has a portal |
| riding | PLAYERS_CARRIED | the same, and `teleport-vehicles` is on |
| wand | PLAYER_INTERACT | somebody has asked for it, until the restart |
| filling | PLAYER_BUCKET, PLAYER_INTERACT | a loaded world has a portal that may be filled |
| purple blocks, fluids | BLOCK_PHYSICS; BLOCK_FLUID_FLOW | a portal of a loaded world is filled so |
| game modes | PLAYER_GAME_MODE_CHANGE | a loaded world has `allow-flight`; later also: game modes have sets of their own |
| falling | ENTITY_DAMAGE | somebody has lost their flight in the air (SoulKit's `Normal`) |
| chat | | `enable-chat-prefix` |

`Needs` is a set of bits, computed with each `View`. Handlers that are needed wake before the new state counts, others rest afterwards. While all handlers of an event rest, the server does not build it.

### 10.2 Parts

`portals`, `netherportals`, `inventories`: a part that is off registers no command and no handler, reads no file and offers no functions. Each is one value in the plugin crate made at the start or not at all, so nothing asks "is this part on?" later. Without `netherportals` its handlers rest for good; `links.toml` is still read, so that a mistake in it shows. Switching one on or off takes a `reload` for its handlers and a restart for its commands **[A]**.

**With `inventories` off** what players have in other sets stays in their record, untouched. The two identities `at` and `bed` belong to worlds, not to this part.

---

## 11. Files, settings, moving over

### 11.1 Files

As in section 16.1 of the specification, and besides `deleted/last`, `work/removed/<key>.toml` (one file for each removed world, so that a damaged one costs nothing else), `inventories/changes.toml`, `versions/` with the last five of each file.

- **Changes** of one property go to the file as one value, so comments and order stay (SoulKit's `Current::change`; `worlds.toml` through `toml_edit`, since SoulKit writes settings with a fixed set of keys). Changes come together through `Soon`: a file is written once a second at most.
- **By hand and by commands at once:** `/worlds reload` compares the file with what was last written and takes over only the difference, so what commands have changed meanwhile stays. If both have changed the same value, the last one to write it counts.
- **What is not understood** stays in the file: a wrong value or an unknown key is named with its line and has no effect. If the file is of a later version, one line says so and unknown keys are not named one by one.
- **`worlds.toml` is damaged** if nobody can say for sure which worlds there are: no TOML, a key that is none, two tables for one world, no environment. That is the state "closed" of section 2.7 of the specification. Loaded worlds go on with what the server knows; no operation starts, no intent is continued.
- **Order of writing:** tables first, then the intent goes. Everything the tables need stands in the intent, so a crash between two files loses nothing.

### 11.2 Settings

`settings!` as in all our plugins: one entry with name, default, bounds and explanation; reference and the file's text come from it. A property of worlds is one entry in `core/world/property/`; from it come reading and writing, `modify` with suggestions, `info`, placeholder, import and reference. They have a macro of their own, `properties!`, because commands need more of them than of settings: each is read and written as the text somebody types, a list grows and shrinks by single values, and it says what can be suggested.

### 11.3 Moving over

`core/import` reads YAML with SoulKit's reader, one file per part of the original, and gives a list of changes with a report; `--dry-run` ends there. Folders are compared as for `import`.

**Players** (SW17, `plugin/players/import`): one pass beside the tick over the files in slices of 0.1 s, each player read, changed and written through the server's calls for players who are offline. Who is in the game is done on their world's thread; who joins meanwhile is done first, in 7.3. The number of the import stands in the record, so a repeated run knows who is done. The server refuses to write data of a player who is just joining **[R]**; that player is done by the login. Two notes in `import/` wait for later: `unfinished.toml` names an import of players that is not over, and `worlds.toml` the spawns and fillings of portals that need their world loaded.

---

## 12. The interface for other plugins

Names, versions, encoding, refusals, orders, extensions and crates are the same for all plugins of this project: [SoulKit, section 13](https://github.com/hthoene/SoulKit/blob/main/docs/architecture.md#13-interfaces-for-other-plugins). Here is what SoulWorlds offers with them.

### 12.1 What plugins use of the original

From its public pages for programmers (section 27 of the specification, [API]) and the add-ons named there. How often each is used is our estimate **[A]**.

| Use | How often | With SoulWorlds |
|---|---|---|
| Alias, name, properties of a world: chat, scoreboards | very | placeholders; `world.get` |
| Is this world managed, which are there: menus, maps | very | `worlds.list` |
| Make, load, delete a world: arenas, islands, dungeons | often | order `world.work` |
| Teleport to a destination, safely | often | order `travel` |
| Hear or stop creating, deleting, teleporting | often | events |
| Which group, what somebody has there | sometimes | `groups.list`, `player.sets` |
| Shares, destinations, portal actions of one's own | sometimes | extension |
| Portals: which is here, made by a plugin | sometimes | `portals.list`, `portal.change` |

### 12.2 Functions

API `soulworlds`, version 1.1. There are `worlds.list` (with the kept ones), `world.get`, `world.change`, `worlds.saved`, `world.work`, `work.get`, `news.wait` and `news.done`; the others are planned.

| Function | Request | Answer |
|---|---|---|
| `worlds.list` (open) | `loaded`, `after`, `count` | names, keys, identities, environments, whether loaded |
| `world.get` (open) | `world`: name, key or identity | the entry with all properties, group of each share |
| `destination.check` | `player`, `to` | may they go there, and if not, why |
| `portals.list` | `world`, `at` | names, boxes, properties |
| `links.list`, `groups.list` | | as the files hold them |
| `kept.list` | | number, former name, identity, time |
| `player.sets` | `player` | which set they carry, which others there are; not their contents |
| `news.wait`, `news.done` (open) | `news`: the number in `soulworlds:world` | nothing |
| **`world.change`** | `world`, properties, `expects`: the versions they were seen with | what has changed, whether it is on the disk; or a conflict |
| `worlds.saved` | the versions somebody has written | which of them are on the disk |
| **`portal.change`**, **`link.change`** | | the same |
| **`world.work`** (order) | `id`, `work`: `create`, `load`, `unload`, `clone`, `regen`, `delete`, `restore`, and what the command takes | `taken`, or the refusal the command would give |
| **`travel`** (order) | `id`, `player`, `to`, `unsafe` | `taken` |
| `work.get` | `id` | `waiting`, `running`, `ended` |

- **An order goes the way of the command:** the same checks, questions to other plugins, intent, queue. Only confirming falls away. A deletion by a plugin is kept like any other.
- **The end** is the event `soulworlds:done`. The number of an order stands in the intent, so it is told after a crash as well.
- **Contents of inventories are not handed out** in the first version: two plugins writing one set is how items double.

- **Whoever wants something runs a line of `/worlds`** (`soulworlds-commands/foreign`): `Behalf` does so for a plugin or a person in a browser, so permissions, checks and questions are written once.
- **A change of several values** runs its lines on a copy of the worlds (`Trial`), which counts if all of them agree and what they go out from is still in force. Otherwise nothing has changed.
- **A version is a checksum of the value,** so nothing about it is stored, and it is the same after a restart.
- **Orders** (`orders`) stand in the intent with plugin and number, their ends in `orders.toml`, the last 1,024 of each plugin. An end is written before it is told.
- **Pages** (`plugin/offer/page`): one file for each page, by SoulKit's agreement for panels. Reading takes the view that is in force and touches neither files nor the tick. A change becomes lines for `Behalf`; a button for work orders it with the number of the request, so a panel finds its end after a crash.

### 12.3 Events

| Event | When | Can be refused |
|---|---|---|
| `soulworlds:ask` | before any work on a world, a property, a journey, a portal; `what` names it | yes; `ask.refuse` with the number of the question gives the reason |
| `soulworlds:world` | created, imported, loaded, unloaded, cloned, regenerated, removed, deleted, restored, exchanged, purged; with name, key, identity, number of the kept world, and for a clone, a restored one or an exchange the other one | no |
| `soulworlds:property`, `:travel`, `:portal`, `:inventory` | afterwards | no |
| `soulworlds:saved` | the file of the worlds was written, or could not be | no |
| `soulworlds:done` | an order has ended | no |

All but the last two have a second name with `-fields` and the same as fields, as in our other interfaces. Only SoulWorlds can publish them.

Each has its own subscription; without a listener it is not built.

- **A question about work** (`plugin/offer`) runs as a task in the background, with a timer of five seconds beside it: whichever comes first carries on, the other finds nothing left to do. So neither the tick nor the queue waits for a listener. `core/outside/question` keeps the reasons of open questions by their number.
- **An operation describes itself** (`Operation::deed`): which world, which other one, which number. `outside::ask` and `Deed::told` make the lines of both events of it, so a new operation is asked about and told without a line in `offer`.
- **The event is told while the intent still stands,** once per operation, so a crash right after it tells it again. A listener that writes in the background calls `news.wait` in its handler and `news.done` once its data are on the disk; `core/outside/following` keeps who is not done, the intent stays as long, for 30 seconds at most. Without that a crash between the two would leave a clone without its plots, for the event would not come again.

### 12.4 Extensions

`<plugin>:soulworlds` with `describe`:

- **`worlds`:** patterns of names the plugin manages itself, and the group whose inventories count there. This is how SoulPlots keeps its plot worlds out of our list. Since it is an extension and not a call, it holds whichever plugin starts first.
- **`destinations`, `actions`, `shares`, `generators`:** names, help, and the function that computes the answer. A share is text or bytes that go into the player's record with the others, at most 32 KiB.
- **Their plugin is gone:** worlds stay left out until the next start, destinations and actions stay as text in the files and say which plugin is missing, shares stay in the record.

### 12.5 What is not offered

- **No Java interface of the original** (specification 17.3).
- **No storage for other plugins.** Meta values are texts for people; whoever has data of a world can keep them in the world's own persistent data, which moves with the folder.

---

## 13. Tests and measurements

### 13.1 Without a server

| What | How |
|---|---|
| **Work on worlds** | the tree of folders in memory (K7) is cut off after every step, write and rename of each operation; then `next` runs as after a start. At the end each folder is in one place, tables fit it, nothing kept is lost. Also with an operation that fails at each step |
| **Names** | delete, create, delete, create the same name; several kept ones; restore by name, number, under another name, as exchange; another environment; `purge-deleted` for each form |
| **The player's record** | random sequences of journeys, game modes, groups changed, worlds deleted and restored, joining, with a cut after each save. A counter of items per owner has to stay the same |
| **Rules** | tables of cases for access, respawning, destinations, links, shares |
| **Import** | files written by the original on the test server of the specification |
| **Time** | benchmarks for the table of portals, a change of sets, computing a `View` with 1,000 worlds |

### 13.2 On a server

`scripts/server.py test` as in the other repositories, with scripted players: each command once; the chain of 5.2 with a player who has a bed, a set and a last place in the old world; **T12**, the server killed at every step of every operation, repeated in a loop.

### 13.3 Targets

T1 to T12 of the specification, on the reference machine. Which package proves them:

| | Measured by | Package |
|---|---|---|
| **T1, T9** | counting allocator; server with 1 and with 1,000 known worlds | SW3, SW19 |
| **T2** | longest tick and time from the command to the arrival, normal world, ten times, with 20 players in the main world | SW2, SW5, SW7 |
| **T3, T4** | 5 GB and 50 GB of made-up region files; ticks of the main world beside it | K7, SW8 |
| **T5, T6** | scripted players | SW7, SW15 |
| **T7, T11** | benchmark; server with 100 players changing in one tick | SW13 |
| **T8** | benchmark; 500 made-up players | SW12 |
| **T10** | 50,000 made-up players | SW17 |
| **T12** | the loop above | SW8, SW13, SW19 |
| **The 5 ms of section 6** | longest single tick of each operation, with a quiet and a busy main world, on a fast and a slowed disk | SW2, then each package |

A target counts as missed only if a quiet machine or counted instructions show it. Runs on shared machines have limits for memory, processor and tasks; many worlds are started in small steps.

---

## 14. Limits of Soulshale, and what we do until they are gone

| | Limit | Until then | Blocks? |
|---|---|---|---|
| **4** | No call to copy a world, and none to move one in a released server (deleting one: `World::delete`) | the plugin does it, at the moment the documentation names **[M3]** | the WASM package only |
| **6** | An idle world costs 16 to 26 µs per tick **[M2]**. From beta.40 on, one without players, loaded chunks and waiting work does a whole tick only every 20 ticks **[R]** | `unload-empty-after`; SW19 measures again | no |
| **7** | The generator of an existing world cannot be changed | the folder is looked at before | no |
| **15** | What `/trim` keeps for undoing stays under the name when a plugin moves the folder. In a new world of this name `/trim undo` could put chunks of the old one where none are yet. `World::move_to` takes it along, but only from one name to another, never to `deleted/<n>` | said in the documentation | no |

The numbers are those of the first plan. **Gone with the version after beta.41:** the speed and the progress of the server's own copy, which was 3 at last (`World::snapshot_limited`, `World::snapshot_progress`), and the names of Java plugins with a generator. **Gone with the version after beta.40:** a consistent state of a loaded world, which was 3 at first (`World::snapshot`), 10 (bonus chest, layers, single biome), the names of registered generators, the pitch of the spawn of a new world, the time of a world's last save, and selectors with conditions in a list of players. **Gone with beta.40:** 21 (an open request for a chunk no longer keeps a world loaded; it ends once the world is gone, on the global owner, and what waited for it only cleans up: `trial_works.py beside-gone`), 22 (`World::all` names loaded worlds only), 1 (1,024 different worlds per run), 5 (joining into a missing world), 9 (converting a format runs beside the tick, so `import` takes such a folder) **[R]**, 8 (`separate-values = true` in `plugin.toml` asks for own values per world, `world_flag::SEPARATE_VALUES` tells whether they are in force), 11 and 13 (`WORLD_LOAD_FAILED` and `WORLD_UNLOAD_FAILED` with the reason), 12 (a name bound to its environment), 14 (`merge_nbt` sets a respawn point) and the missing sentence about moved folders. So are 2 and 17 (unloading that waits for the disk), 18 (`create` in the tick of `unload`) and 19 (copies of worlds whose files name the dimension after them), tried again at `fae5b6ce0` (16.2). 16 (the table of block states, put together in the tick for each new world) went with `65939923e`, and 20 (a world begun and not finished, which `World::delete` did not know) with `4b4c54c0b`, both tried at `e7ca334e7` (16.3). **No limit stops us from building.**

---

## 15. Order of the work

Each package is finished by one developer, with its tests, texts, suggestions, reference and its part of `scripts/server.py test`.

### 15.1 In the other repositories

| Package | Goal | Files | Needs |
|---|---|---|---|
| **K5** Asking with a number, handlers that rest | `Question` with a number to type, whom to ask at all; `Wake` in `soulkit-server` | `soulkit/src/command/`, `soulkit-server/src/{kit,wake}.rs` | – |
| **K6** Travel | chunks, safe place over a trait, the step, waiting, giving up; SoulPlots goes over to it in a second change | `soulkit/src/place.rs`, `soulkit-server/src/travel.rs` | – |
| **K7** Folders | copy, rename, flush, size, delete, same disk?; the tree in memory with a cut | `soulkit/src/folders/`, `soulkit/src/testing/` | – |
| **K8** Price | items and money, ledger from SoulPlots | `soulkit/src/price.rs`, `soulkit-server/src/price.rs` | – |
| **G19** SoulGuard: regions follow the identity | the identity beside the regions; at `WORLD_LOAD` with another one they are put aside and those of this identity taken; `soulworlds:world` copies them for a clone | `soulguard-core/src/store`, `soulguard/src/worlds` | –; the last part SW18, **done** |
| **PL28** SoulPlots: plots follow the identity | the same for areas; refuses `soulworlds:ask` for its worlds; claims worlds of plots | `soulplots-core/src/store`, `soulplots/src/{areas,contract}` | –; the last two SW18, **done** but for claiming, which waits for worlds to claim (its OW3) |
| **E3** SoulEdit: history follows the identity | a key per identity in `worlds.json`; new ground under the same identity gets another one | `souledit-commands/src/identities.rs`, `souledit/src/renewed.rs` | –; the last part SW18, **done** |

**G19, PL28 and E3 help without SoulWorlds as well:** today a world deleted by hand and made again under the same name has the regions of the old one.

### 15.2 Foundation and the first world

| Package | Goal | Files | Needs |
|---|---|---|---|
| **SW1** Foundation | repository as SoulPlots': scripts, lints, native package, four crates, `/soulworlds version`, `cargo check` for WASM, lists for commands, properties, settings and handlers with one line per entry. **Done on 2026-12-25** | `Cargo.toml`, `scripts/`, `package/`, the frame of each crate | – |
| **SW2** Trial | throwaway plugin that answers section 16: longest ticks of each operation, the same name in one run, also with another environment, killed after a rename, identity kept by a new folder, respawn point, size and time of a set, worlds of older servers under another name. **Done on 2026-12-25** | none here; results in section 16 | – |
| **SW3** Worlds in memory | `Entry`, properties, `View`, `Needs`, names. **The types land first and alone** | `core/{world,view,name}`, `plugin/needs` | SW1 |
| **SW4** Files and settings | settings of the server, `worlds.toml`, versions, damaged files, `reload`, `config` | `core/{store,settings}` | types of SW3 |
| **SW5** Work on worlds 1 | `next`, intent, queue; create, import, load, unload, remove; waiting for worlds that come and go, and for backups; the start with worlds from `[extra-worlds]` and other plugins | `core/work`, `plugin/{works,folders,opened}` | types of SW3, K7, **beta.40** |
| **SW6** Commands 1 | create, import, load, unload, remove, list, info, modify, who, confirm, generators, help, debug | `commands/{world,modify,list,admin}` | types of SW3, K5 |
| **SW7** Travel | destinations, `tp`, `spawn`, `setspawn`, `check`, anchors, access, limit, fee, passengers, teleports of others | `core/{destination,access}`, `plugin/travel`, `commands/travel` | types of SW3, K6, K8 |

**M1:** create a world while players play on, go there, unload, load, restart. T1, T2, T5 and the 5 ms measured. Shown on 2026-12-25, section 16.3.

### 15.3 The first version to try

| Package | Goal | Files | Needs |
|---|---|---|---|
| **SW8** Work on worlds 2 | clone, regenerate, delete, `deleted`, restore, exchange, `purge-deleted`, limits of `deleted/`, counting (5.4), crash loop. **Done on 2026-12-25**, section 16.7 | `core/{work,kept}`, `plugin/works`, `commands/kept` | SW5, SW6 |
| **SW9** Rules of a world | game mode, flight, hunger, healing, weather, fighting, difficulty, distances, beings, purging, game rules, border, meta. **Done on 2026-12-25**, section 16.4 | `plugin/{opened,handler}`, `commands/{being,rule}` | M1 |
| **SW10** The player's record | `at`, `bed`, beds set aside and given back; joining, first spawn, join destination, respawning. **Done on 2026-12-25**, section 16.8 | `core/{carried,respawn}`, `plugin/players` | M1; SW8 for its last test |
| **SW11** Nether and End | links by name and command, journeys, leaving the End, beings. **Done on 2026-12-25**, section 16.5 | `core/link`, `plugin/{travel/portals,handler/links}`, `commands/link` | SW7 |
| **SW12** Portals | boxes, table, wand, SoulEdit's selection, actions, filling, vehicles and beings, messages. **Done on 2026-12-25**, section 16.6 | `core/portal`, `plugin/{portals,handler/{portals,filling},travel/boxes}`, `commands/portal` | SW7 |

**M2:** everything but inventories, to try on a real server. T3, T4, T8 measured.

### 15.4 Completing the first version

| Package | Goal | Files | Needs |
|---|---|---|---|
| **SW13** Inventories: the change | groups, shares, sets, the change of 7.2, game modes, last location, damaged data, crash loop. **Done on 2026-12-25**, section 16.9 | `core/{group,carried}`, `plugin/players` | SW10 |
| **SW14** Inventories: commands | groups, toggle, conflicts, `view`, `modify`, `give`, `bulkedit` with undo, changes for everybody. **Done on 2026-12-26**, section 16.12 | `commands/inventory`, `core/carried/changes` | types of SW13 |
| **SW15** Worlds that come and go | `unload-empty-after`, `load-on-visit`, `most-loaded`, waiting while joining, `usage`. **Done on 2026-12-25**, section 16.10 | `plugin/rest`, `commands/admin` | SW7, SW10 |
| **SW16** Moving over 1 | worlds, anchors, settings, portals, links, groups, report, `--dry-run`. **Done on 2026-12-26**, section 16.13 | `core/import` | SW4, SW11, SW12; types of SW13 |
| **SW17** Moving over 2 | players of the original, `playerdata import`. **Done on 2026-12-26**, section 16.13 | `core/import/players`, `plugin/players/import` | SW13, SW16 |
| **SW18** Other plugins 1 | placeholders, events of 12.3, the extension `worlds`. **Done on 2026-12-25**, section 16.11 | `core/outside`, `plugin/offer`, `api` | SW8, SW7 |
| **SW19** Measurements and server tests | T1 to T12, the loop of T12 over all operations, several of our plugins on one server. **Done on 2026-12-26**, section 16.14 | `scripts/` | M1; grows with each package |
| **SW20** Documentation and release | README, reference, moving over, for operators, `scripts/release.sh`. **Done on 2026-12-26** but for publishing | `docs/`, `package/` | all |

**M3:** first release, native.

### 15.5 Later

| Package | Waits for |
|---|---|
| **SW21** Functions, orders and the other extensions of 12 | M3 |
| **SW22** Sign portals | M3 |
| **SW23** `dumps` as a file, suggestions for generators | M3 |
| **SW24** Cloning a loaded world, **done** (16.16) | |
| **SW26** WASM package | limit 4 |

### 15.6 Dependencies

```mermaid
flowchart LR
    SW1["SW1 Foundation"] --> SW3["SW3 In memory"]
    SW2["SW2 Trial"] --> M1
    SW3 --> SW4["SW4 Files"] --> M1(("M1"))
    SW3 --> SW5["SW5 Work 1"] --> M1
    SW3 --> SW6["SW6 Commands 1"] --> M1
    SW3 --> SW7["SW7 Travel"] --> M1
    K7["K7 Folders"] --> SW5
    K5["K5 Asking"] --> SW6
    K6["K6 Travel"] --> SW7
    K8["K8 Price"] --> SW7
    M1 --> SW8["SW8 Work 2"] --> M2(("M2"))
    M1 --> SW9["SW9 Rules"] --> M2
    M1 --> SW10["SW10 Record"] --> M2
    M1 --> SW11["SW11 Links"] --> M2
    M1 --> SW12["SW12 Portals"] --> M2
    SW10 --> SW13["SW13 Inventories"]
    M2 --> rest["SW13 to SW20"] --> M3(("M3<br/>release"))
    SW18["SW18 Events"] --> G19["G19, PL28, E3:<br/>their last parts"]
```

**Which Soulshale they need**

| Soulshale | Packages |
|---|---|
| **beta.39** is enough | K5 to K8, G19, PL28, E3; SW1, SW3, SW4, SW6, SW7 |
| **beta.40** | **SW5:** `World::find` tells when a world has gone, events tell what failed and why; creating, loading and unloading without holding up the server (16.2). On beta.39 it finds unloaded worlds as well. **SW8:** `World::delete`, another environment under an old name. **SW10:** `not_loaded` when joining. **SW15:** worlds that come and go by themselves without holding up the server |
| nothing new themselves, but they follow M1 and with it SW5 | SW9, SW11 to SW14, SW16 to SW20 |

This branch names the SDK `245261f29` of `dev` after beta.41; beta.41 and older refuse the plugin.

### 15.7 Four developers at once

| Step | Dev A | Dev B | Dev C | Dev D |
|---|---|---|---|---|
| 0 | SW1 | K7, SW2 | K6 | K5, K8 |
| 1 | SW3 | SW5 | SW7 | SW6 |
| | SW4 | | | |
| **M1** | | | | |
| 2 | SW9 | SW8 | SW10 | SW12, SW11 |
| **M2** | | | | |
| 3 | SW16 | SW15, SW18 | SW13 | SW14 |
| 4 | SW17 | SW19 | help with SW19 | SW20 |
| **M3** | | | | |
| beside it | G19, PL28 and E3 by whoever is free; their first parts need nothing of the above | | | |

**Without collisions:** each package owns its folders in the tables above. Common to all are the lists (one line per addition) and the types of SW3; changes to these land on their own. Two packages meet in three places:

| Place | Who |
|---|---|
| `core/carried` | SW10 makes the record with `at` and `bed`; SW13 adds sets; SW14 only `changes` |
| `plugin/players` | SW10, then SW13; SW17 a file of its own |
| `plugin/handler` | one file per topic, one line in the list |

### 15.8 Growing: how something new is added

| New | Place |
|---|---|
| **Property of worlds** | one entry in `core/world/property/`; if a handler needs it, a line in `core/view/rules.rs`, which gives its bit and the topic it wakes |
| **Command** | one file in `commands/<area>/`, one word in the list |
| **Operation** | one file in `core/work/`: intent, steps, what follows which find. Queue, crash safety, progress, events and orders come with it; the test that cuts it off runs over all operations in the list |
| **Destination, portal action, share** | one file, one line in its list |
| **Setting** | one entry of `settings!` |
| **Handler** | one file, its topic, one line in `needs` |
| **Part** | one value made at the start, a section in the settings, a folder in each crate |
| **Something else that belongs to a world** | a field in `core/belongings.rs`, which stands in `kept.toml`, leaves and comes back with the world; a row in 5.5 of the specification |

---

## 16. Assumptions: what the trial has shown, what is open

### 16.1 Tried in SW2

On 2026-12-25 with Soulshale `dev` at `55dbc7e9d`, small worlds, a throwaway plugin. The machine has 32 threads and was shared, with a load of 65 to 240. So times are given without those in which the server's thread waited for a processor, and instructions were counted as well, which no load changes. Without an operation the same part of the tick took 0.03 ms, at most 1.7 ms, over 400 ticks each.

| Assumption | Result |
|---|---|
| The server's thread is held for at most 5 ms by creating, loading, unloading | **Wrong at `55dbc7e9d`,** each of the 30 creations and 30 loadings of every run set and nearly every unloading with a save was above it; the table below. 16.2 has what has changed since |
| Renaming a world's folder there takes below 0.1 ms, also on a slow disk | Nearly: 0.11 to 0.15 ms, at most 1.2 ms in 360 renames. `World::delete` takes 0.8 ms, at most 3.3 ms |
| A folder moved after unloading stays as it is when the server is killed at once | Yes, five of five: all files the same after the next start, nothing back in the old place, a new world of the name has none of the old blocks, the moved one all |
| The same name in the same run, ten times, with changing environment and players going in | Yes, ten of ten, each with an identity of its own and no old block |
| An identity put into an empty folder is kept | Yes, also with another seed, normal and Nether |
| The respawn point of a player can be read and set through their data | Yes; after dying the player woke there |
| A set of 41 items: below 0.1 ms, below 4 KB; 20 sets do not slow down saving | Ordinary items yes: 0.04 ms, 1.8 KB. Decorated ones no: 0.3 ms, 13.5 KB. Saving stays the same (7.6) |
| A world in a folder of its own can be opened as a copy under another name | Only if its files name the dimension as the game does; since `fae5b6ce0` always (4.4) |
| A world still known after its `WORLD_UNLOAD`, or 60 s without that event, stays loaded | Not needed any more: `WORLD_UNLOAD_FAILED` comes at once, seen with a plugin that refuses, a player who comes and a backup |

**The longest part of a tick, in ms.** Medians of six runs (idle or 20 walking players and 300 animals in the main world; syncs of 0.1 ms, those of the real disk, syncs of 30 ms), each with 10 creations and loadings of every kind:

| Operation | Normal | Nether | Flat | Of it waiting for the disk | Instructions, millions |
|---|---|---|---|---|---|
| create | 110 to 169 | 51 to 64 | 46 to 74 | none | 837 / 441 / 442 |
| load | 99 to 132 | 40 to 56 | 41 to 55 | none | 752 / 353 / 344 |
| unload, just visited, syncs of 0.1 ms or the real disk | 97 to 220 | 75 to 184 | 74 to 136 | all but 10 to 19 | 10 |
| the same, syncs of 30 ms | 1,386, busy 2,802 | 1,283, busy 2,735 | 1,194, busy 2,670 | all but 7 to 9 | |
| unload, unchanged, syncs of 0.1 ms or the real disk | 16 to 33 | 18 to 28 | 22 to 57 | all but 3 to 4 | |
| the same, syncs of 30 ms | 765, busy 2,232 | 772, busy 2,359 | 767, busy 2,312 | all but 4 to 7 | |
| unload without saving | 2 to 3 | 2 to 8 | 2 to 6 | | |

- **Creating and loading are certain:** they are computing alone, and the counted instructions are far beyond 5 ms on any processor.
- **Unloading:** certain for a slow disk. With fast syncs a good part of the wait is the loaded machine, where the writing thread gets its turn late; on a quiet one it will be less. What is computed on the server's thread after a visit, 10 to 19 ms, is above the target by itself.
- **"Busy" doubles the syncs,** not because of the ticks but because the data of 20 more players are saved.

Other than ordinary items are exchanged within T7 because SW13 keeps them unpacked while their player is in the game (7.6).

### 16.2 Creating, loading and unloading, tried again

On the same day with Soulshale `dev` at `fae5b6ce0`, beside `55dbc7e9d` on the same machine: two servers at a time, one of each, with the conditions changed round. The load was 12 to 145 on 32 threads. With each version 144 worlds were created and loaded, a third each normal, Nether and flat; half of the time 20 more players and 300 animals moved in the main world, and half of the time each sync took 30 ms.

**The longest piece on the server's thread, in ms,** without the time it waited for a processor. Medians, the longest in brackets:

| Operation | Before: whole | of it computing | Now: whole | of it computing | Above 5 ms by computing |
|---|---|---|---|---|---|
| create, normal | 120 (187) | 120 (187) | 15 (20) | 14 (19) | all 48 |
| create, Nether or flat | 53 (80) | 53 (79) | 13 (25) | 13 (25) | all 96 |
| load | 49 (207) | 49 (206) | 1.7 (56) | 1.5 (5.3) | 1 of 144 |
| unload, just visited, the real disk | 82 (519) | 13 (47) | 2.7 (5.4) | 2.7 (5.4) | 1 of 72 |
| the same, syncs of 30 ms | 1,850 (3,280) | 8 (21) | 3.0 (5.9) | 2.9 (5.9) | 1 of 72 |
| unload, unchanged, the real disk | 18 (121) | 3.3 (7.4) | 1.5 (3.4) | 1.5 (3.4) | none of 48 |
| the same, syncs of 30 ms | 1,500 (2,482) | 5.1 (11) | 1.6 (3.5) | 1.2 (3.5) | none of 48 |
| unload without saving | 2.3 (38) | 2.0 (4.4) | 1.3 (10) | 1.0 (2.3) | none of 48 |

- **What is the server's and what the machine's:** the thread's time on a processor is given separately, and instructions do not depend on the load at all. In millions, for the operation and the ticks of a second around it: create 102, 102 and 98 for normal, Nether and flat (before 837, 441, 442), load 6 to 7 (752, 353, 344), unload 6 to 7 (10).
- **No sync ran on the server's thread.** With slow syncs an unloading waited no longer than with the real disk, a loading 0.1 to 0.7 ms in the median. Where a piece of loading or unloading took clearly longer than it computed, other programs had the processors: the thread that had to answer was not running.
- **Whole ticks** still took 60 to 470 ms now and then. The server's thread computed next to nothing in them and waited for the threads of the worlds. It happened as often between the operations as in them and with both versions alike: 0.7 % of all ticks waited for more than 60 ms although nothing in the whole server was synced. That is the loaded machine.
- **The server ticks meanwhile.** While worlds were unloaded with syncs of 30 ms, 6,274 ticks passed, 50 ms apart in the median, and 1.5 % of them came more than 75 ms after the one before; at rest it was 1.1 %. Before, one tick of each unloading took 0.8 to 3.4 s.
- **From the call to `WORLD_LOAD`:** creating 0.2 s, at most 1.4 s; loading 0.1 s, at most 0.9 s; about as long as before. From `unload(true)` until the world is gone: 0.1 to 0.3 s, with syncs of 30 ms 0.8 to 2.4 s, with 21 players 2.3 to 3.9 s, at most 6.2 s.
- **Changes in the main world** do not make it longer: with 400 changed chunks there an unloading held the thread for 2.5 to 5.3 ms, without them for 2.5 to 4.5 ms, five times each.

| Tried | Result |
|---|---|
| `load` in the same tick as `unload` | three of three: the world goes, all events come, it is loaded again with the same identity. Before, it was gone without a word |
| A world in a folder of its own whose files name the dimension after it, as a copy under another name | opens with its blocks; before, "no matching dimension" |
| Killed 50 to 2,400 ms after `unload(true)`, 20 players and one more in the main world, who had moved items between themselves, a chest in the leaving world and one in the main world until the end | 22 of 22: each of the nine items was there exactly once after the next start, 15 times killed while the world was being written |
| Killed right after the folder was moved away | five of five as in 16.1 |
| The same name ten times in one run | ten of ten as in 16.1 |
| A plugin refuses, a player comes, a backup runs | `WORLD_UNLOAD_FAILED` with the reason, as in 16.1 |

A loss of power was not tried.

### 16.3 M1: create, go there, unload, load, restart

On the same day with Soulshale `dev` at `e7ca334e7` and release builds, on the shared machine with 32 threads. `scripts/measure_works.py`, ten rounds each: the longest whole tick from the command until 0.3 s after its answer. The load was 34 without other players and 40 with 20 who walk about in the main world.

| | Median, nobody else | Median, 20 players | Longest, 20 players |
|---|---|---|---|
| nothing, for comparison | 3.1 ms | 4.9 ms | 17 ms |
| create, normal | 4.2 ms | 5.0 ms | 26 ms |
| load | 4.1 ms | 5.0 ms | 25 ms |
| unload | 4.1 ms | 4.4 ms | 46 ms |
| create and go there | 14.7 ms | 13.0 ms | 24 ms |
| load and go there | 11.2 ms | 11.2 ms | 50 ms |

- **The longest ticks are the machine's:** they come without any work on worlds as well. In two more runs at a load of 50 and 65 all figures were higher and scattered more, those without work too: a creation then took 9 to 10 ms in the median, nothing 5 to 6 ms, and single arrivals took 4 to 7 s.
- **T1:** SoulWorlds has no handler awake and is not called in any tick (`/soulshale profile`, 20 s). With it and one more flat world the server has 1.9 MB more memory of its own, the world included.
- **T2:** from `create` to the arrival 0.63 s in the median, at most 0.75 s, with 20 players in the main world; the traveller sets out while the world is opening and waits for it. No tick above 25 ms.
- **T5:** two ticks from the command to the other world, at most three. It was five until journeys stopped waiting a tick for chunks that are there and for an answer that comes at once.

| Tried (`scripts/trial_works.py travel`) | Result |
|---|---|
| Two players set out to a world that is opening, by `create` and by `load` | they arrive as soon as it is open, looking as `-f x,y,z:pitch:yaw` says, also after a restart |
| The world does not open | the traveller is told that it is not loaded, at once |
| It is unloaded or removed while somebody is on the way | they turn back at once and stay where they are. If a chunk is being made for them, the server refuses the unloading until that is done (limit 21); asked again, the world goes |
| `unload --remove-players` with somebody inside | they go to the main world, then the world goes |
| A limit on players in a world that comes and goes | the handler of teleports is awake exactly while the world is open |

### 16.4 SW9: rules of a world

On 2026-12-25 with Soulshale `dev` at `e7ca334e7` and a release build, on the shared machine with 32 threads at a load of 45. `scripts/measure_rules.py`: 20 players walk about in a world, first without a rule, then with hunger, healing, fighting, weather, advancements and portals forbidden, flight allowed and an exception for monsters. Then 4,097 beings are removed there, ten times.

| | |
|---|---|
| no rule set | all handlers rest; 0.009 ms per tick, nearly all of it the clock of the trial build |
| with all these rules | 0.04 to 0.06 ms per tick, less than 1 % |
| longest tick, beings only standing there | median 9.5 ms, longest 59 ms |
| longest tick while they are removed | median 15.0 ms, longest 57 ms |
| until all are gone | 46 ticks in the median, at most 62, with `limits.tick-time` at 2 ms |

The two longest ticks are not alike: removing takes 2.5 s, the look before it half a second, and on a busy machine a longer look finds longer ticks. Telling players who see them costs the server far more than anything here: 4,097 armour stands in one place in front of 20 players made every tick last about 260 ms, with or without us.

`scripts/trial_works.py rules` tries each rule at once, after unloading and loading and after a restart; `beside` has a region of SoulGuard in the world.

### 16.5 SW11: Nether and End

`scripts/trial_works.py links links-terms links-things links-off links-lava links-lava-waiting links-lava-things` tries, on 2026-12-25 with Soulshale `dev` at `e7ca334e7`:

| Tried | Result |
|---|---|
| Nether there and back, by name and by command | the way back ends in the portal one came from |
| End there and back | one stands on the platform; back at the spawn, or at the bed if it is in the linked world |
| No link, switched off, target not loaded or removed | one stays, is told why, and the server sends the push out of a Nether portal; the scripted player does not follow it |
| Target opening | one arrives |
| Player limit, access, fee | hold on both ways; the fee is taken once |
| An item through both portals, a being out of the End | arrive, on the platform and at the spawn |
| A cart with a player, target full | both stay; with room both arrive |
| An End portal over lava: refused by limit, access, fee, link or a closed target; waiting for a spawn, leaving the server or the target closing meanwhile | one stands on a frame, unhurt, with all things |
| The same for an item, a pig and a cart with a player; the main world's own portal with a fee | beside the portal; item and pig arrive once the target is open |
| Restart, `parts.netherportals` off | links are kept; no command, all handlers rest |

### 16.6 SW12: portals

`scripts/trial_works.py portals portals-worlds portals-things portals-fill` tries, on 2026-12-25 with Soulshale `dev` at `e7ca334e7`; `editor` has SoulEdit on the server:

| Tried | Result |
|---|---|
| Walking through a portal over the border of two chunks, on both sides of it | one arrives; walking on inside, over the border too, is not entering again |
| Right for the portal, access and player limit of the world behind it | one stays and is told why |
| Price of the portal and fee of the world | both are taken once, or neither |
| Commands as the player and as the console | the first with the rights of the player |
| Target not loaded, opening, removed; a place in the same world | one stays and is told, or arrives as soon as it is open |
| A portal in the air whose target is not loaded | one stands beside it |
| A cart and a boat with players, one of whom would have to pay | with the setting all arrive, still on it, with the game mode of the world; if one would have to pay, all stay |
| A cart alone, a cow, an item; the same with a target not loaded | cart and cow arrive once and stay there, each only with its setting; the item stays, and so does the cow |
| Water, lava and purple blocks, a stone set and taken away beside them | they stay in the box; `frame-materials`, the right to fill, `clear-on-remove` and `portals-default-to-nether` hold |
| Restart; the last portal removed | the portal works as before; its handlers rest |
| SoulEdit's selection, `select`, a sphere | becomes a portal, is selected in SoulEdit, is refused |

- **T8:** `scripts/bench.sh 500_players`: 1,000 portals in a world and the steps of 500 made-up players between them, at a load of 70 to 87. Running takes 13 to 15 µs per tick, that is 26 to 30 ns per player; all of them flying 60 blocks per second 36 to 41 µs, 71 to 82 ns per player. In the slowest run at such a load it was 80 ns for those who run.
- **Without a portal** in a loaded world all handlers of portals rest, so the server does not build the events for us.
- Soulshale `dev` at `fae5b6ce0` still lets players off a vehicle that a plugin moves within a world; `e7ca334e7` does not.

### 16.7 SW8: copied, made anew, deleted, brought back

`scripts/trial_works.py kept kept-people kept-refused cut-clone cut-regen cut-delete cut-restore cut-exchange cut-purge-deleted` tries, on 2026-12-25 with Soulshale `dev` at `12956dafd` and `e7ca334e7`. A mark in the folder of each world tells where it is:

| Tried | Result |
|---|---|
| The same name deleted and created nine times in one run, also as another environment | each new world is empty and another one; each old one is kept under its number |
| Restore by name, by number, under another name, in exchange; several of one name, a name that is taken | as the specification says; identity, rules and border as before |
| Regenerate with the same and with another seed | the same identity; rules, border and spawn stay unless reset |
| Clone of a loaded and of an unloaded world; restart | another identity; the source is loaded again if it was |
| `keep-for` set to 0, a damaged `kept.toml` | kept ones go at once; the damaged one stays and comes back by its number |
| Somebody inside | refused with the hint, or sent out and back |
| A generator that is missing, a folder that cannot be renamed | the state before, with the reason |
| The server killed eight times in each operation, at other moments each time | each folder in exactly one place, nothing kept is lost, no old chunk in a new world |

`cut_tests.rs` goes through every state between two steps in memory, with a full disk and worlds on another disk as well. A disk that is really full and a loss of power were not tried on a server.

- **Our own part of a tick** is the rename: 0.11 to 0.27 ms, once 2.1 ms in twelve.
- **Longest whole tick,** `scripts/measure_works.py` at `e7ca334e7`, five rounds at a load of 44, which is the machine and the server's own opening and closing of worlds:

| | Median | Longest |
|---|---|---|
| nothing, for comparison | 4.8 ms | 11 ms |
| create, load, unload, as before | 6.1 to 6.4 ms | 21 ms |
| clone | 9.7 ms | 20 ms |
| regenerate | 10.0 ms | 23 ms |
| exchange | 8.1 ms | 12 ms |
| delete, restore | 8.8 and 5.5 ms | 12 and 34 ms |
| delete at once, purge | 8.8 and 9.5 ms | 55 and 19 ms |

- **T3, T4 in small:** `scripts/measure_files.py 512 4` at a load of 65. Copying 512 MB takes 3.1 s, which is the 200 MB/s of `files.copy-speed` with everything around it; 5 GB would be about 26 s. Its longest tick, 12.5 ms in the median and 69 ms at most, comes when the copy opens; while files are copied ticks are as without. At a load of 94 it was 48 ms, 108 at most. Deleting takes 0.2 s until the answer, purging as long until the last file is gone, both with ticks as without. The full sizes wait for a machine with room for them.
- **A server at `12956dafd`** needs 100 to 280 ms in a tick for each world it opens, with this work and without it; `e7ca334e7` does not.

### 16.8 SW10: the player's record

`scripts/trial_works.py players-join players-gone players-beds players-kept players-crash players-respawn` tries, on 2026-12-25 with Soulshale `dev` at `12956dafd`:

| Tried | Result |
|---|---|
| First spawn, join destination, the own bed as one, one that leads nowhere, the permission to stay | one appears there and never anywhere else first; without a destination where one was, and the console is told |
| Joining without the right to be in the world one left | the main spawn; the place is kept |
| The world is not loaded, or was made anew under the same name | the main spawn; the place in the old one is kept under its identity |
| The world has another name now; joining right after the start | one appears where one was; the login waits |
| A respawn point in a world that is made anew and comes back, with the player in the game and away | set aside and given back, or let go for a newer one |
| `delete`, `restore … exchange`, `restore … as` | respawn point and place are set aside and come back with the world, under another name too |
| `regen`, with the player away and sent out | the world is the same one: respawn point and place stay |
| Killing the server 0 to 1.5 s after two worlds have changed places, six times | there is one respawn point, with the server or set aside |
| A record of a later version | is set aside, the player gets in and begins anew |
| Dying: scattered, not scattered, out of a Nether, at a bed, bed gone, `bed-respawn` off, `respawn-world`, that world not loaded | as the specification says |
| Leaving an End that belongs to no world | one gets out |

- **Put right in Soulshale since** (`d18f2a9cf`), tried on `9f2a647da`: whoever left while riding arrives at the chosen place, and a world somebody has left can go while they are in the game, if they were put into another one while joining.
- Respawn anchors and many players joining at once: 16.14.

### 16.9 SW13: inventories

On `e7ca334e7`, with players of our own who move, die and click (`scripts/trial_works.py groups-sets groups-hands groups-death groups-modes groups-join groups-last groups-beds groups-crash groups-rules`). All items somebody has, worn or put away, are counted before and after.

| Trial | Seen |
|---|---|
| Two groups and a world without one, 41 slots and the ender chest full, effects, health, experience; twenty times there and back at once; a restart | everything is there once and as it was |
| Pointer and crafting grid full with a full inventory; an open workbench; a chest filled in the moment before | nothing is dropped; what had no room comes back once there is some |
| Dying in a world of one set and coming back in one of another, items kept and scattered | what death leaves stays there, the other set is untouched |
| Game modes with sets of their own, switched on and off again | nothing is lost by switching |
| Joining somewhere else than one left; groups changed meanwhile; the world deleted meanwhile | one carries what belongs where one is, the other set is kept |
| A mistake in `groups.toml`, at a reload and at the start | nobody's inventory changes |
| Last location with each of its settings; beds of groups | as the specification says |
| Killing the server at eight moments around changes with a chest in between | everything is there once |
| Shares a group leaves alone, the permission, the part off and on again, a world deleted and restored | as the specification says |

**Time,** on a machine with 16 threads under a load of 17 to 30, in ms:

| 41 slots both ways | 200 changes one after the other: middle (least) | a single one every 20 ms: middle (least) | the first after joining |
|---|---|---|---|
| ordinary items | 0.023 (0.022) | 0.16 (0.13) | 0.16 |
| decorated items | 0.069 (0.066) | 0.27 (0.21) | 0.27; 0.8 to 1.3 before the work moved beside the tick |
| decorated, and 27 more in the ender chest | 0.144 (0.134) | 0.39 (0.32) | 0.61 |

- **The computing is within T7; a single change among other work is not.** The same calls take three to five times as long then, evenly over all of them, because the processor has to fetch code and data again. With 20 players in one tick each took 0.2 to 0.3 ms, beside 6 to 11 ms of the server's own for each arrival.
- **The ender chest** can only be read and written slot by slot. Empty slots cost nothing, full ones 2 to 3 µs each. Gone since `f9ba0d650`: all 73 slots go in one call, below.
- **Tried and left:** the format of the network for items, because it changes with the version.
- **The server's stamp alone** says since 2026-12-26 that an item is a known one: Soulshale makes stamps with a secret key since `94275b108`. The version of the interface does not tell it, but no release lies between that and the SDK this plugin is built with, and older ones refuse the plugin by its interfaces **[R]**. A known slot of the ender chest is not read at all. `scripts/measure_sets.py 3` on `9f2a647da`, trial packages in turns, in ms, two runs of each at load 10 to 15 (three more at 21 to 63 gave the same picture):

  | 41 slots both ways | one after the other, middle (least): with comparing → without | one in each tick, middle: with → without |
  |---|---|---|
  | ordinary items | 0.027 to 0.028 (0.024) → 0.028 to 0.042 (0.024) | 0.17 → 0.17 to 0.18 |
  | decorated items | 0.058 (0.043) → 0.048 to 0.051 (0.042) | 0.24 → 0.24 to 0.25 |
  | decorated, and 27 more in the ender chest | 0.095 to 0.096 (0.088) → 0.092 to 0.094 (0.068) | 0.33 → 0.34 |

  So decorated items gain up to an eighth and the full ender chest a fifth at best, when changes follow each other. **A single change among other work gains nothing and still misses the 0.1 ms:** there the time goes into fetching code and data again, not into comparing.
- **All 73 slots in one call** (`f9ba0d650`), where 41 went in one and the ender chest slot by slot. `scripts/measure_sets.py 1`, trial packages in turns, three runs of each at load 40 to 99, the middle of each run in ms:

  | 41 slots both ways | one after the other: before → now | a single one: before → now |
  |---|---|---|
  | ordinary items | 0.031, 0.032, 0.049 → 0.022, 0.024, 0.030 | 0.20 to 0.22 → 0.18 to 0.28 |
  | decorated items | 0.054, 0.061, 0.083 → 0.045, 0.075, 0.077 | 0.29 to 0.33 → 0.27 to 0.35 |
  | decorated, and 27 more in the ender chest | 0.125, 0.128, 0.154 → 0.053, 0.091, 0.097 | 0.38 to 0.49 → 0.31 to 0.33 |

  The full ender chest gains about a third, and is within T7 now when changes follow each other. Ordinary items gain a little; with decorated ones no difference shows. A single change still misses the target.
- **Size (T11):** 0.7 KB for a record with a set of ordinary items, 12.4 KB with decorated ones, 21 KB with 27 more in the ender chest.
- Not tried: sets of real players. A hundred players in one tick: 16.14.

### 16.10 SW15: worlds that come and go

`scripts/trial_works.py rest rest-clock rest-ways rest-boxes rest-join rest-most rest-crowd` tries, on 2026-12-25 with Soulshale `dev` at `e7ca334e7`:

| Tried | Result |
|---|---|
| Empty for its time, with the clock of the server and with time that is skipped | goes, saved; stays while somebody is there |
| A forced chunk | stays, and the console hears of it once |
| `/worlds tp`, alone and two at once; a Nether portal, an End portal, a portal between places | the world opens and they arrive |
| Somebody who may not go, and a thing | open nothing |
| Joining where one was; dying with `respawn-world`, and with a respawn point, in a world that rests | it opens, and one appears there |
| `most-loaded` with players in all worlds, with one just left, with one empty; at the start | refused with the reason, refused, makes room; no more are loaded than allowed |
| Four players who come, go and leave the game all the time, five worlds, three at once, and killing the server in the middle | nobody is sent out, no error, and each world has what was built in it |

`scripts/measure_rest.py`, on a busy machine (load 14 to 23 with 32 threads):

| Measured | Result |
|---|---|
| Processor time per tick, 20 loaded worlds, 23 known | 2.18 ms |
| The same with 1,003 known | 2.14 ms, and 15 MB more memory |
| Longest whole tick when nothing happens | median 3 to 5 ms |
| while a world is unloaded | median 4 to 5 ms, once 28 ms |
| while one is opened for a visitor and they arrive | median 9 to 11 ms |
| Longest SoulWorlds itself has held up a tick | 0.4 to 2.3 ms |

- **Changing worlds costs the server a tick of 10 to 55 ms** now and then, once 123 ms for the first one after the start, also into a world that is loaded already. It is the server's own step, not work of ours.
- **After a way through a portal the server holds the chunks there for 15 seconds.** A world can go only after that.
- Worlds of SoulPlots beside it, a chunk held by a plugin, a rider on the way to a resting world, a backup that begins during an unload: 16.14.

### 16.11 SW18: other plugins

`scripts/trial_works.py outside outside-visitor family` tries, on 2026-12-25 with Soulshale `dev` at `e7ca334e7`:

| Tried | Result |
|---|---|
| Each operation with a plugin that uses `soulworlds-api` alone (`examples/neighbour.rs`) | it is asked before and hears of it afterwards, with both worlds and the number of the kept one |
| A refusal of a deletion, a property and a journey | the reason is shown, nothing has changed |
| A plugin that thinks for seven seconds | the work begins after five, the console says so, no tick waits |
| Placeholders, also with the original's names; switched off | as the specification says |
| A world of another plugin's own | is not taken in, and work on it is refused |
| SoulGuard, SoulPlots and SoulEdit: `clone`, `delete`, a new world under the name, `restore ... as` after a restart, `restore ... exchange` there and back, `regen` | regions and plots are where they belong each time, `regen` is refused while a plot has an owner, `//undo` does not write into new ground and does again in the former one |

- Killing the server between the end of an operation and its event: 16.14.

### 16.12 SW14: commands for inventories

`scripts/trial_works.py carried-menu carried-play carried-many carried-regroup` tries, on 2026-12-26 with Soulshale `dev` at `e7ca334e7`. All items of all players are counted before and after, worn, put away and on their way.

| Tried | Result |
|---|---|
| Taking out and putting in for a player who plays, who is in another world, who is away; the ender chest; two who click the same slot | everything is there once; who only looks takes nothing |
| Two who edit at random while the owner goes, joins and leaves, with the server killed in every second round, eight rounds | everything is there once |
| 25 players, 24 of them away, emptied and taken back; the server killed 0 to 0.12 s after each of the two, eight times | both go on at the next start, everything is there once |
| `@all`: at once for those who are here, for others when they come; undo after a restart | as it should be |
| Groups made, changed and deleted with somebody in the world and somebody away | a world that leaves begins with a copy, also for whoever was away |

- **The kill found a mistake:** a change was marked as done while the records still waited for the disk. It is marked only afterwards now.
- **Time:** 25 players take 0.1 to 0.6 s beside the tick. The change of 7.2 costs what it did: at least 0.026 ms for ordinary and 0.064 ms for decorated items both ways, under a load of 90, against 0.022 and 0.066 under one of 17 to 30.
- Not tried: thousands of players in the game at a change for everybody, the WASM build on a server, items of other plugins, a loss of power.

### 16.13 SW16 and SW17: moving over

`scripts/trial_works.py import import-cut import-refused import-files` tries, on 2026-12-26 with Soulshale `dev` at `e7ca334e7`, with files made up after what the original writes (`scripts/foreign.py`).

| Tried | Result |
|---|---|
| Worlds, anchors, portals with their fillings, links, groups, settings and players, shown before with `--dry-run` | the dry run changes no file and tells the same; the original's files are as before |
| Somebody who plays meanwhile, somebody who joins later, a second time after both have played | what they carry stays, the other sets are there once with name and damage; the second time changes nothing |
| 1,500 players, the server killed six times in the first half second of each run | it goes on by itself; everybody has each set once. It says how it ended before a busy disk has everybody; `import/unfinished.toml` stays until then |
| Damaged files, players and worlds nobody knows, items the server does not know | named and left out, or kept until the server knows them; all others come |
| `playerdata import` out of another server's folder, once more, with `--replace`, and after a clearing for everybody that was still to be done | the set of the file, once; the clearing takes nothing of it |

- **Time (T10):** `scripts/measure_import.py 50000` with four files for each player: 138 s beside the tick, 1.3 million items, from 133 to 169 MB. The longest tick was 166 ms with other work on the machine (load 80), and the longest SoulWorlds itself held one up was 2.7 ms.
- **Whose ticks these are:** in two runs with 8,000 players, 19 and 376 ms with the import, 30 and 123 ms in the same time without it. SoulWorlds itself held one up for 10.7 and 0.9 ms at most, the first in a run with a load of 71; what took it so long is open. The limit of 50 ms can only be confirmed on a quiet machine.
- **How:** players are done on the background owner in slices of 0.1 s. What is lost is in the report before a player is changed, and the number of the import is in the player's record, so what has begun can begin again.
- **Against the original:** the folders it wrote itself (Core 5.9.0, Portals 5.3.0, NetherPortals 5.1.0, Inventories 5.3.7 on Paper 26.1.2; seven worlds, three portals, three groups, two players, items in both forms) were read once by hand. That found that `links.yml` goes by world and not by kind of portal, which is put right.
- Not tried: real players' files of a large server, balances of a plugin for money, files of version 4 beyond their refusal, the WASM build on a server, a loss of power.

### 16.14 SW19: crashes, crowds and other plugins

On 2026-12-26 with Soulshale `dev` at `e7ca334e7`, on a shared machine whose load stands beside each figure. `scripts/trial_works.py` runs the trials: `crash-*` (`trial_crash.py`), `crowd-*` (`trial_crowd.py`), `beside-*` (`trial_beside.py`), and `groups-*` and `cut-*` again on the merged state.

| Tried | Result |
|---|---|
| **T12:** 1,000 kills in four series of 250, random operations on four names with two players who carry marked items (`ROUNDS=250`) | each folder is in one place, nothing kept is lost, nobody has less or more |
| 40 kills between the end of an operation and its event | the event comes at the next start each time |
| Two kills in one start, a backup during an unload | nothing lost |
| 32 kills around the end of `clone` and others with SoulGuard and SoulPlots | regions and plots are with the copy |
| 100 players who log in at once, also into a world that is opened for them or is gone; who change their group in one tick, twelve times; `bulkedit` and its undo while all of them wander, and killed | all are where they belong, everything is there once |
| `bulkedit` for 24 players who are away, killed once and twice before it is through | goes on at the next start, everything is there once |
| Respawn anchor, a rider on the way to a resting world, items with data of other plugins | as the specification says, the data unchanged |
| A chunk held by a plugin; entry fee and price of a portal with a plugin for money; worlds of SoulPlots with `unload-empty-after`; the action `server` behind a real proxy | as the specification says |

**What it found, all put right:**

- **A deleted world stayed in `worlds.toml`** if another thread was busy with a change at that moment: the state that counts was written, which lacks what still waits for its turn. Files are written from the newest state now, each under its lock.
- **Two copies made one after the other under one name were the same world** for players, regions and plots, see 3.2.
- **A copy lost its plots** if the server died right after "is there", because SoulPlots writes in the background: `news.wait` and `news.done`, 12.3.

**Targets.** The server without SoulWorlds runs beside it where that says something.

| | Result | Verdict |
|---|---|---|
| **T1** | Processor time of an idle server 405 µs a tick with and without (release package, load 80, median of nine each): no difference to be seen, and no handler runs in a tick. Memory 2.1 and 2.5 MB more in two runs of the release package | time met; memory **missed** by up to 0.5 MB |
| **T2** | Created and arrived after 0.57 s, 1.97 s at most (load 35); 1.41 and 4.16 s (load 53). Longest tick 29 ms, 31 ms when nothing happens (load 35); once 134 ms (load 53) | time met; ticks met at load 35 |
| **T3** | 5 GB in 27 to 30 s (load 48 to 108). While it copies the longest tick of a second is 4.9 ms in the median, 5.8 ms without. The second in which the copy opens had one of 49 and 74 ms (load 97) | time met; the tick of opening is open |
| **T4** | 5 GB: 0.2 s until the answer, purged in 0.4 to 0.6 s with ticks of 5 ms at most | 50 GB not testable now, the disk has no room; the 100 ms were not measured alone |
| **T5** | in the next tick, once after two | met |
| **T6** | 0.35 s, 0.45 s at most (load 35); 0.62 and 1.25 s (load 53) | met |
| **T7** | 0.055 to 0.082 ms in the median of 600 to 1,200 changes, with 100 in each tick (load 63 to 125). All 100 together 8 ms by the median, but 48 ms on average at load 63 to 90, where single ones wait up to 49 ms for a processor. A single change among other work 0.16 to 0.39 ms, 16.9 | one change among many met, a single one missed; 100 in a tick: what is left is the server's, below |
| **T8** | 0.015 ms for 500 who run, 0.030 ms for 500 who fly fast (load 98) | met |
| **T9** | 1,000 known instead of 20: 0.2 MB more, start not longer (release package, load 39 to 57) | met |
| **T10** | see 16.13; 2,000 players in 4.3 s, longest tick 75 ms, 17 ms without, 6.3 ms of it at most in SoulWorlds (load 98) | time met; ticks open |
| **T11** | 0.6 to 0.7 KB | met |
| **T12** | above | met; a loss of power was not tried |

- **100 players who change world and inventory in one tick** (`scripts/measure_beside.py crowd 4`, release packages in turns, three runs of each at load 72 to 115): that tick takes 281 to 367 ms, before the exchange in one call 447 to 499 ms. The server without SoulWorlds beside it took 173 to 319 ms.
- **What is left is the server's.** Four servers side by side on `f9ba0d650`, two runs of five such ticks each at load 69 and 92, the middle in ms:

  | 100 players to another world in one tick | run 1 | run 2 |
  |---|---|---|
  | without SoulWorlds | 184 | 335 |
  | without SoulWorlds, a function changes the 41 slots of each in the same tick | 483 | 628 |
  | with SoulWorlds, both worlds in one group | 170 | 256 |
  | with SoulWorlds, another set in each | 377 | 485 |

  So the journey costs nothing to be seen here, and exchanging a set no more than any other way of changing 41 slots. The server sends each changed slot to its player as a packet of its own, and the armour to all who see them; which of the two weighs more was not taken apart.
- **100 who log in at once** are there after 1.2 s with a longest tick of 80 ms; `bulkedit` for 100 takes 0.45 to 0.49 s with one of 39 to 66 ms. There is no figure without SoulWorlds for either.
- **`travel` was red now and then** in earlier packages. Twelve runs in a row at a load of about 55 were green, so the cause was not found.
- Not tried: a loss of power, a full disk on a server, 50 GB, real players' sets.

**Repeated on the released beta.40,** on 2026-12-26: `cut-*`, `crash-*`, `groups-*`, `beside-*` and `family` with the released packages of the others are green, as are `/rg takeback`, `/plot takeback` and a portal to another server through the released proxy. Beta.39 refuses the plugin and starts without it. The machine was never quiet:

| | Result at a load of 50 to 80 |
|---|---|
| **T2** | Created and arrived after 2.5 s, 7.7 s at most (four rounds): time met. The tick was 39 ms in the median and 62 at most, 10 and 13 when nothing happens: ticks **not shown at this load** |
| **T3** | 5 GB in 28.6 s: time met. The longest tick of a second is 7.6 ms in the median, 4.0 without; the second in which the copy opens had one of 46 ms, and one of 170 ms came while it was copied, 63 without: **not shown** |
| **T7** | A single change among other work 0.05 to 0.11 ms, a change alone 0.20 to 0.36 ms with 0.06 to 0.17 at least: as before, a single one with cold caches is missed |

- **What it found, put right:** `adjust-spawn` was a property without effect. A world whose spawn lies in deep powder snow let nobody arrive, and T2 waited in vain. `works/ground.rs` moves it now, the trial is `spawn`. A journey to the spawn waits for it, no longer than `teleport.wait-at-most`.
- T2, T3 and T7 on a quiet machine are still to be done.

**Repeated on `f9ba0d650`** (after beta.40), where worlds are opened and saved by other code: `cut-*`, `crash-*`, `groups-*`, `carried-*`, `beside-*` but for `beside-proxy`, which was not run, and `family` are green. That includes 400 kills in the four series (`ROUNDS=100`), 80 double kills with one of them during the start, and 48 kills around a payment (`beside-paid-*`). T2 and T3 on a quiet machine are still to be measured.

### 16.15 Pages in a browser

Tried with the trial packages of SoulWorlds and SoulPanel on a server of the state e7ca334e7, with the service, two players and two sessions in Chromium.

| Tried | Result |
|---|---|
| Create a world, change its alias, a game rule and a setting | in force and in the files |
| The same value in two sessions; a command in between | the slower one is shown both values and decides |
| Delete with somebody there | refused, then done with "send away first" after a yes in the game |
| Bring it back | there with its folder and properties |
| A player without the permissions for changing, creating, deleting and groups | refused with the name of the permission; the page of the groups is not there |
| Kill in the middle of a copy of 3 GB (30 MB were written) | nothing of the copy left, the first world whole, the page says why it is over; a second copy succeeds |

On 2026-12-26 at `9f2a647da`, on a branch with the SDK `d18f2a9cf`:

| Tried | Result |
|---|---|
| Make a portal, give it a destination after a yes in the game, walk through it, a price below nothing, a box in a world that is not there, delete it | as said on the page; mistakes are refused |
| Make a group, add a world from the proposals, delete it | in force and in the file |
| Make a world anew with another seed, with somebody there | refused, then done with "send away first"; the old state is among the deleted ones |

**Found and put right:** nobody but the console could make a portal on the page, because the command also notes whose it is; and a group could not be made, because a panel asks for the name alone. It begins with the world of its name now.

**Reading takes nothing from the tick but processor time.** On beta.40 with the release package, 1,000 portals, 100 known and 8 loaded worlds, asked as SoulPanel asks; six rounds of 5 seconds each at a load of 60 to 110, medians:

| Meanwhile | Tick, mean | Tick, P95 | 13 requests: all pages, tables of 100 rows, two searches, a portal and a world |
|---|---|---|---|
| nothing | 2.9 ms | 6.6 ms | |
| 1 session without a pause | 4.0 ms | 9.2 ms | 19 ms |
| 20 sessions, half a second apart | 3.6 ms | 8.2 ms | 45 ms |
| 20 sessions without a pause | 4.0 ms | 9.3 ms | 72 ms |
| 20 threads that only count, without SoulWorlds | 4.6 ms | 12.8 ms | |

Tables and objects are not even answered on a tick: `busy`. The counting threads cost the tick as much, so it waits for a processor and not for the pages.

### 16.16 Loaded worlds that are copied while they run on

Tried on 2026-12-26 with Soulshale `dev` at `94404bcf4` by `scripts/trial_clone.py`: `trial_works.py clone-running clone-quiet clone-main clone-beside clone-cut`, besides `cut-clone`, `crash-steps`, `crash-start-clone`, `crash-backup`, `crash-storm-0`, `crash-storm-1`, `outside` and `family`.

| Tried | Result |
|---|---|
| Copy a world of 800 MB while somebody is in it and blocks change at two ends of it, in different files of the region | nobody leaves, the world stays the same one; both ends in the copy are of the same moment, and it has rules and border, or not with the switches |
| Copy a quiet world and compare the files | all are equal but those with name, identity, spawn, time and weather |
| Copy the main world and its Nether | the copies have blocks, border and game rules; one can go there and delete them |
| Unload the world, unload and delete others, and `unload-empty-after` meanwhile | the first is refused as being worked on, the others happen after the copy, and none is closed before |
| Stop and kill in the middle, twice each | no part of the copy, said once at the next start |
| Kill after each change on the disk, also between the server's copy and our identity | the copy is whole and known, or there is none |
| Backup at nine moments around it | the copy waits, both are whole |

**A server where a plugin stores the chunks** was tried only in the tests of the core.

**Ticks:** `scripts/measure_files.py 2048 4` at a load of 29, with the trial package. The file system shares blocks between files, so 2 GB took the server 0.8 s; elsewhere it takes as long as the disk needs. The longest tick of a copy was 8.4 ms in the median and 10.5 at most, 3.1 and 11.1 in the seconds in which nothing happens; opening the copy is part of it. With 800 MB and somebody building it was 18 ms at loads of 28 and 53.

**With a limit and the server's word how far it is:** tried on 2026-12-28 with Soulshale `dev` at `245261f29`: `trial_works.py clone-slow clone-beside clone-running clone-cut outside`. 400 MiB at `copy-speed = 20` took 21.9 s at a load of 55 and were told four times; another world was unloaded meanwhile, and a stop of the server took 0.1 s and left no part of the copy. There files cannot share blocks. Where they can, a copy takes hardly any time, whatever the limit. `/worlds generators` and `--generator VoidGen:high` were tried by hand with a small Java plugin and the Open Bukkit Layer built from its `main` at `184f067`; 0.1.56 does not name such plugins yet.

### 16.17 Still open

| Assumption | Matters for | Confirmed by |
|---|---|---|
| A moved folder is still true after a loss of power, with both folders above flushed | 4.4 | T12 |
| Real players' sets, less alike than those of the trial, do not slow down saving | 7.6 | the first server to try it |
| Safe places of kinds other than `e:`, vehicles in portals of the original | as marked in the specification | SW7, SW12, each with the original beside it |

---

## 17. Risks

| Risk | Effect | What we do |
|---|---|---|
| A folder is moved or deleted that should not be | a world is lost | only folders named in an intent or below `deleted/` and `work/` are touched; identity is compared before; deleting for good begins with a rename inside our own folders; links to other places are never followed |
| Items doubled or lost by separate inventories | damaged economy | one save (7.1), one step (7.2), counting tests with cuts, SW13 is not split |
| Another plugin moves or deletes worlds at the same time | wrong tables | we compare what we find, never what we remember; unknown finds stop the operation |
| Another plugin separates inventories as well | items lost | each start looks for known ones by their id and names them (`plugin/players/notice`), the import as well; the part can be switched off |
| Creating, loading and unloading hold up the tick: **has happened** (16.1), and is gone (16.2, 16.3) | the promise is not kept | each package measures again |
| The player's file grows with many sets | slower saves | empty sets take nothing, measured, a way out in 7.6 |
| Deleted worlds fill the disk | the server stops writing | `at-most`, the size in each answer, a check of free space before copying |
| Travel, folders and price in SoulKit bend towards SoulWorlds | the next plugin does not fit | SoulPlots uses them right after |
| Similarity to the original | legal trouble | only public documentation and observed behaviour; own texts; the lint looks for traces |
