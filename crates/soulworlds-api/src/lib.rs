//! Hears from another plugin what becomes of worlds, refuses it, and claims worlds of its own.
//!
//! ```no_run
//! use soulworlds_api::sdk::prelude::*;
//! use soulworlds_api::{ASK, Claim, WORLD, What, claim_worlds, refuse};
//!
//! struct Arena;
//!
//! impl Plugin for Arena {
//!     fn load(load: &mut Load<Self>) -> Result<Self> {
//!         // Everything here works without SoulWorlds as well: then nobody asks or tells.
//!         ASK.listen(load, |_, ctx, asked| {
//!             if asked.what == "delete" && asked.name == "arena" {
//!                 refuse(ctx, asked, "A tournament is running there.");
//!             }
//!             Ok(())
//!         })?;
//!         WORLD.listen(load, |_, _, world| {
//!             if world.change == What::Cloned {
//!                 soulworlds_api::sdk::info!("{} is a copy", world.name);
//!             }
//!             Ok(())
//!         })?;
//!         // These this plugin makes and deletes by itself.
//!         claim_worlds(load, "arena", [Claim::new("round_*")])?;
//!         Ok(Self)
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! | | |
//! |---|---|
//! | [`ASK`], [`refuse`] | what is about to happen, and how to say no |
//! | [`WORLD`] | what has become of a world: a copy, new ground, deleted, restored, exchanged |
//! | [`follow`] | time to follow it in the background, safe from a crash |
//! | [`PROPERTY`], [`TRAVEL`], [`PORTAL`], [`INVENTORY`] | values of worlds, journeys of players, portals, what players carry |
//! | [`LIST`], [`world`], [`change`] | the worlds there are, and their properties |
//! | [`Work`] | makes, loads, copies, deletes and restores worlds, and says how it has ended |
//! | [`claim_worlds`], [`Claim`] | worlds your plugin looks after itself |
//! | [`SOULWORLDS`] | says whether SoulWorlds is there |
//!
//! **Keep data by the identity of a world,** not by its name: [`WorldChanged`] says which data move
//! with which world.
//!
//! The crate has no logic: SoulWorlds uses the same descriptions. `docs/api.md` in its repository is
//! made from them, for authors who use another language.

#![forbid(unsafe_code)]

mod claim;
mod events;
mod follow;
mod work;
mod world;

use soulkit_api::sdk::Ctx;
use soulkit_api::{Api, Function, Heard, record};

pub use claim::{ADDS_VERSION, Adds, Claim, claim_worlds};
pub use events::{
    ASK, Asked, Dressed, INVENTORY, PORTAL, PROPERTY, PortalUsed, PropertyChanged, TRAVEL,
    Travelled, WORLD, Was, What, World, WorldChanged,
};
pub use follow::{DONE, Follow, News, WAIT, follow};
pub use soulkit_api::{Conflict, Fault, Outcome, Reason, Refused, Stored, Version, Versions, sdk};
pub use work::{
    Deed, Done, ENDED, End, Order, PROGRESS, Progress, Reset, State, WORK, WORKS, Work, progress,
};
pub use world::{
    ARE_SAVED, CHANGE, Change, Changed, Details, GET, Kept, LIST, Listed, MOST_SEEN, OnDisk, SAVED,
    Saved, Seen, Unsure, Which, Worlds, change, world,
};

/// Compiles the example of the guide.
#[cfg(doctest)]
#[doc = include_str!("../../../docs/for-developers.md")]
struct Guide;

/// The version of the interface, not that of the plugin.
pub const VERSION: (u32, u32) = (1, 1);

/// Calls the functions of SoulWorlds, and says whether it is there.
pub static SOULWORLDS: Api = Api::new("soulworlds", VERSION);

record! {
    /// Why something SoulWorlds asks about shall not happen.
    pub struct Refusal {
        /// The number of the question.
        ask: u64,
        /// The reason, one sentence for whoever wants it, without colours. Only 256 letters are shown.
        text: String,
    }
}

/// Says why. Only while the question is being asked; one that is over is `not-found`.
pub const REFUSE: Function<Refusal, ()> = Function::open(
    "ask.refuse",
    "Says why a plugin cancels `soulworlds:ask`. It refuses nothing by itself: cancel the event as \
     well.",
);

/// Keeps what is asked about from happening, and says why, in one sentence for whoever wants it.
pub fn refuse(ctx: &Ctx<'_>, asked: &mut Heard<Asked>, why: &str) {
    asked.cancel();
    let text = why.to_owned();
    let why = Refusal {
        ask: asked.ask,
        text,
    };
    // It is refused in any case. Without this the player only hears that another plugin is against it.
    let _ = SOULWORLDS.call(ctx, &REFUSE, why);
}

#[cfg(test)]
mod tests {
    use soulkit::testing::Reference;
    use soulkit_api::Unknown;
    use soulkit_api::Value as _;
    use soulkit_api::extension::describe;
    use soulkit_api::sdk::data;
    use soulkit_api::testing::Interface as _;

    use super::*;

    const ABOUT: &str = "\
What other plugins can do with SoulWorlds, for authors in any language. Plugins in Rust use the crate \
`soulworlds-api`, whose documentation has an example.

Version 1.1. A plugin listens to the events by their names, calls the functions of the interface \
`soulworlds` as Soulshale's guide for calls between plugins describes it, and offers a small interface \
itself to claim worlds. All of it works whichever of the two plugins starts first, and none of it costs \
anything while nobody listens.

- **Each event has two names,** and a plugin listens to one of them. Those with `-fields` have the \
  fields below, for every language. The others say the same as lines of `key=value`, in which `\\n` \
  stands for the end of a line and `\\\\` for `\\`; `from.name` is the key `from-name` there.
- **Only SoulWorlds can publish them.** A plugin can still fire an event with such a name, so look at \
  the source the server names, or subscribe with the flag `GENUINE`. The crate does it.
- **Who listens to the lines comes first.** If one of them cancels `soulworlds:ask`, it is decided, and \
  those who listen to the fields do not hear of it.";

    const ASKING: &str = "\
`soulworlds:ask` comes before SoulWorlds begins with something, at a time when nothing has changed yet. \
Whoever cancels it keeps it from happening. The event itself carries no reason, so a listener calls \
`ask.refuse` with the number of the question while it handles the event; the player then reads \"arena \
does not allow it: …\".

- **Silence is consent.** For work on a world SoulWorlds asks beside the tick and waits five seconds at \
  most. If a listener has not come back by then, the console says so and the work begins. So answer at \
  once, from what you know; what takes longer does not belong into this handler.
- **The handler may run on any thread,** and for work on a world its context has no world.
- **Not asked:** what SoulWorlds does by itself (worlds that are loaded at the start, kept worlds whose \
  time is over, work a crash has cut off), what other plugins do with a world, and teleports by others.
- **It is not a promise.** Afterwards the work can still fail. What has happened tells `soulworlds:world`.";

    const TELLING: &str = "\
`soulworlds:world` tells what has happened, once it is on the disk.

**Whose data are they?** A plugin that keeps something for places in worlds should remember it by the \
`identity`, not by the name:

| `change` | What it means for your data |
|---|---|
| `created`, `imported` | A world with its own identity. Under the same name there may have been another one |
| `cloned` | The world has a new identity and the same ground as `from`: copy what belongs to that one |
| `regenerated` | The same identity, but new ground: what is about blocks is wrong now. The old state is `kept` |
| `deleted` | Put the data aside. With `kept` the world can come back with its identity |
| `restored` | The identity is back, perhaps under another name than in `from`. If its identity is another one than that of `from`, it lives on beside the world it was a state of: treat it as a copy |
| `exchanged` | `left` has gone and is `kept`, and this one has taken its name. The same identity in both: the same world in another state |
| `purged`, or `deleted` without `kept` | If `last` is true, no world with this identity is left: its data can go |

- **An event can come twice** if the server has crashed right after the first one. Do the same again \
  without harm: do not copy into a world that has data already.
- **Who writes in the background asks for time:** call `news.wait` with the number in `news` while you \
  handle the event, and `news.done` once your data are on the disk. Until then SoulWorlds keeps the work \
  written down, so after a crash you hear the event again, and nobody can begin something else with this \
  world. After 30 seconds it goes on without you and says so on the console. Who writes within the \
  handler needs neither.
- **A new world can be open for some ticks** before you hear of it.
- **Worlds others load and unload** are told as well, as far as SoulWorlds knows them; those that are \
  loaded at the start, and those that rest while nobody is in them, are not. The server's own events tell \
  of these.";

    const CHANGING: &str = "\
Since version 1.1. Properties have the names and the values of `/worlds modify`, always as text.

- **Nobody overwrites anybody:** `world.get` gives a version of each value if you ask for them. Send those \
  you have seen in `expects`: if somebody else was faster, nothing changes, and `conflict` says what it is \
  now.
- **It counts at once and is on the disk a moment later.** `worlds.saved` says of the versions you got \
  whether they are: `saved`, `waiting`, `failed` or `different`, if somebody has changed them since.
- **A plugin has all rights,** as the console has. Check yourself whom you let change something.";

    const WORKING: &str = "\
Since version 1.1. Make up a random UUID, keep it, and order the work with it.

- **The same UUID never works twice,** so send the call again if you do not know whether it has arrived.
- **Nobody is asked:** what `/worlds` would ask a player, such as before it deletes a world, counts as \
  answered.
- **After a restart** ask `work.get`: work that had begun goes on by itself, and how it ends stays known.
- **How many may be open** at the same time for one plugin, the operator sets with \
  `api.max-open-orders`.";

    const CLAIMING: &str = "\
A plugin that makes, loads and deletes worlds by itself says so by offering a small interface: `<its \
id>:soulworlds`, version 1.0, with the one function below. SoulWorlds finds it, whichever of the two \
starts first and whichever is loaded anew, and asks once each time. In Rust `claim_worlds` does that.

- **SoulWorlds leaves such worlds alone:** it does not take them in by itself, does not load them at the \
  start, does not list them, and refuses work on them with the name of your plugin. The main world, its \
  Nether and its End cannot be claimed.
- **Inventories:** the worlds belong to the group you name, instead of the one the operator has set.
- **It holds until the server stops,** also when your plugin goes: nobody else shall take its worlds.
- **Two plugins that claim the same world:** the first one counts.
- **The function is open,** so no grant is needed. Only if both plugins are WASM builds SoulWorlds needs \
  one: `/wasm grant soulworlds plugins.call.<plugin>`, and then `/worlds reload`.
- **The operator can shut a plugin out** with `api.denied-plugins`, or all with `api.enabled`.";

    #[test]
    fn the_reference_is_up_to_date() {
        let mut page = Reference::plain("The interface of SoulWorlds", ABOUT);
        page.section("Refusing", ASKING);
        page.event(&ASK);
        page.function(&REFUSE);
        page.section("What becomes of worlds", TELLING);
        page.event(&WORLD);
        page.function(&WAIT);
        page.function(&DONE);
        page.section("Other events", "");
        page.event(&PROPERTY);
        page.event(&TRAVEL);
        page.event(&PORTAL);
        page.event(&INVENTORY);
        page.section("Reading and changing worlds", CHANGING);
        page.function(&LIST);
        page.function(&GET);
        page.function(&CHANGE);
        page.function(&ARE_SAVED);
        page.event(&SAVED);
        page.section("Work on worlds", WORKING);
        page.function(&WORK);
        page.function(&PROGRESS);
        page.event(&ENDED);
        page.section("Worlds of your own", CLAIMING);
        page.function(&describe::<Adds>());
        page.check(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/api.md"));
    }

    #[test]
    fn a_claim_needs_no_group() {
        let adds = data!({ "worlds": data!([data!({ "worlds": "plot_*" })]) });
        let adds = Adds::read(&adds, Unknown::Refused).unwrap();
        assert!(adds.worlds[0].group.is_none());
        let claim = Claim::new("round_*").group("games").into_data();
        assert_eq!(claim, data!({ "worlds": "round_*", "group": "games" }));
    }
}
