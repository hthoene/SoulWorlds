# SoulWorlds for other plugins

What a plugin on a Soulshale server can use of SoulWorlds. It works whichever of the two starts first, costs nothing while nobody listens, and does nothing if SoulWorlds is not there. All events and functions with their fields, for any language, are in [the interface](api.md); this page shows how they are meant to be used.

- [A whole plugin](#a-whole-plugin)
- [Refusing something](#refusing-something)
- [Keeping data about worlds](#keeping-data-about-worlds)
- [Worlds of your own](#worlds-of-your-own)
- [Changing and creating worlds](#changing-and-creating-worlds)
- [Placeholders](#placeholders)
- [Other languages](#other-languages)
- [What there is not](#what-there-is-not)

## A whole plugin

It counts the matches in each world, keeps `arena` from being deleted during one, and looks after the worlds `round_*` itself.

```rust,no_run
use std::collections::HashMap;

use soulworlds_api::sdk::prelude::*;
use soulworlds_api::sdk::{export_plugin, services};
use soulworlds_api::{ASK, Claim, WORLD, What, claim_worlds, refuse};

#[derive(Default)]
struct Matches {
    is_playing: bool,
    /// By the identity of the world, not by its name.
    counts: HashMap<Uuid, u32>,
}

impl Plugin for Matches {
    fn load(load: &mut Load<Self>) -> Result<Self> {
        ASK.listen(load, |this, ctx, asked| {
            let ends_it = matches!(&*asked.what, "delete" | "regenerate" | "unload" | "remove");
            if this.is_playing && asked.name == "arena" && ends_it {
                refuse(ctx, asked, "A match is on.");
            }
            Ok(())
        })?;

        WORLD.listen(load, |this, _, world| {
            let Some(identity) = world.identity else {
                return Ok(());
            };
            let from = world.from.as_ref().and_then(|from| from.identity);
            if world.change == What::Cloned {
                // Perhaps this comes a second time after a crash: only if there is nothing yet.
                if let Some(count) = from.and_then(|from| this.counts.get(&from).copied()) {
                    this.counts.entry(identity).or_insert(count);
                }
            } else if world.last {
                // No world with this identity is left, and none can come back.
                this.counts.remove(&identity);
            }
            Ok(())
        })?;

        claim_worlds(load, "matches", [Claim::new("round_*").group("games")])?;

        let command = Command::literal("match")
            .requires_level(2)
            .then(
                Command::literal("start").executes(|this: &mut Self, _, given| {
                    this.is_playing = true;
                    let world = World::find("arena")?;
                    let mut identity = Uuid::NIL;
                    world.info(|info| identity = info.uid)?;
                    *this.counts.entry(identity).or_default() += 1;
                    let text = "It begins. %soulworlds_playercount_arena% are there.";
                    given.reply(&Text::plain(services::resolve_placeholders(None, text)?))?;
                    Ok(1)
                }),
            )
            .then(
                Command::literal("end").executes(|this: &mut Self, _, given| {
                    this.is_playing = false;
                    let counts: Vec<_> = this.counts.values().collect();
                    given.reply(&Text::plain(format!("It is over. Matches: {counts:?}")))?;
                    Ok(1)
                }),
            );
        load.command(command)?;
        Ok(Self::default())
    }
}

export_plugin!(Matches);
```

The crate `soulworlds-api` is in this repository and only on Git, as long as SoulWorlds is not released. It brings the SDK `soulshale-plugin` with it as `soulworlds_api::sdk`, so that both are of the same version:

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
soulworlds-api = { git = "https://github.com/hthoene/SoulWorlds" }
```

## Refusing something

`soulworlds:ask` comes before SoulWorlds creates, imports, loads, unloads, removes, copies, regenerates, deletes or restores a world, changes one of its properties, takes a player there or lets a portal act. Nothing has changed yet. `refuse` cancels it and says why:

```text
/worlds delete arena
SoulWorlds » matches does not allow it: A match is on.
```

The `matches` in front is the id of the plugin that has refused.

- **Answer at once,** from what you know. SoulWorlds waits five seconds at most for work on a world, and then begins without you. No tick waits for that; a journey or portal is asked about within the tick.
- **It is not a promise** that the work succeeds. What has happened tells `soulworlds:world`.
- Work that goes on after a crash, and worlds that are loaded at the start, are not asked about.

## Keeping data about worlds

**A name says little:** `arena` can be deleted, made anew and brought back as `arena-old`. The `identity` goes with the world, and the SDK names it as `uid` in `World::info`. So keep data by it, and go by [this table](api.md#what-becomes-of-worlds) for what to do with each change. In short:

- `cloned`: copy what belongs to `from`, unless you have something for the new identity already.
- `regenerated`: the same identity, but what you know about blocks and places is wrong now.
- `deleted` with a number in `kept`: leave it alone. The world can come back.
- `last` is true: delete it.

**An event can come twice** after a crash, so do each step in a way that does no harm the second time.

`PROPERTY`, `TRAVEL`, `PORTAL` and `INVENTORY` tell in the same way of a value that has changed, a player who has arrived, a portal that was used, and what a player carries that was exchanged.

## Worlds of your own

If your plugin makes, loads and deletes worlds itself, claim them as above. SoulWorlds then neither lists nor loads them, and refuses commands for them with your plugin's name. `group` says whose inventories count there; without it the operator decides.

## Changing and creating worlds

`LIST` and `world` tell which worlds there are and what their properties are, `change` changes properties, and `Work` creates, loads, copies, makes anew, deletes and restores. [The interface](api.md) has all fields.

```rust,no_run
use soulworlds_api::sdk::prelude::*;
use soulworlds_api::{Change, Fault, Work, change, sdk, world};

/// Ends the fighting in an arena, unless somebody else is just changing that.
fn calm(ctx: &Ctx<'_>) -> std::result::Result<(), Fault> {
    let arena = world(ctx, "arena")?;
    let mut calm = Change::of("arena").set("pvp", "false");
    if let Some(seen) = arena.versions.and_then(|all| all.get("pvp").cloned()) {
        calm = calm.expect("pvp", seen);
    }
    change(ctx, calm)?;
    Ok(())
}

/// Copies it. `WORKS.listen(load)?` in `load` is needed once to hear the end.
fn copy(ctx: &Ctx<'_>) -> std::result::Result<(), Fault> {
    Work::copy("arena", "arena-2").sending_away().start(ctx, |_, end| {
        sdk::info!("the copy: {end:?}");
        Ok(())
    })?;
    Ok(())
}
# fn main() {}
```

- **They go the way of the commands,** with the same checks and questions to other plugins. Only the confirmation falls away: what a plugin wants it has decided. A deleted world is kept like any other.
- **Do not write over others:** ask for the versions with the properties and send back the one you have seen. If the value is another by now, the change is refused as a conflict, with the present value.
- **In force is not on the disk.** The answer to a change says which of both it is; `soulworlds:saved` tells the rest.
- **Work takes longer than a call.** It is taken or refused at once, and `soulworlds:done` tells how it has ended, by the id you gave it. The same id again does nothing. After a crash the end is told as well; ask with `progress` if you may have missed it.

## Placeholders

`services::resolve_placeholders(player, text)` fills in those of SoulWorlds as well as all others. They are about the world the player is in, or about the one named behind: `%soulworlds_alias%`, `%soulworlds_playercount_arena%`. [All of them](reference.md#placeholders). Those with the names of Multiverse, `%multiverse-core_alias%`, work too as long as no other plugin answers them.

## Other languages

Each event has a second name with `-fields` behind it, such as `soulworlds:world-fields`, whose fields every SDK of Soulshale can read. [The interface](api.md) names the fields and the functions.

## What there is not

- **No functions for portals, groups, links, journeys and what players carry yet.** A plugin can run the commands of SoulWorlds as the console until there are.
- The operator can shut out a plugin with `api.denied-plugins`, or all of them with `api.enabled`. Placeholders and events stay, claims and calls do not.
