//! What commands do with inventories: menus, gifts, changes for many players and changes of groups.

use std::sync::{Arc, Mutex};

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_server::sdk::{ItemStack, OfflinePlayer, World, scheduler};
use soulkit_server::trouble;
use soulworlds_commands::{Asker, BeforeAndAfter, Edit, Gift, Inventories, Show};
use soulworlds_core::carried::changes::{Change, What, Who};
use soulworlds_core::carried::{Order, Told, wrap};
use soulworlds_core::group::{Copies, Owner, left};
use soulworlds_core::settings::Settings;
use soulworlds_core::store::{Configured, Files, Renewed};
use soulworlds_core::view::{Status, View};

use super::menu::{Hands, Wanted, failed_line};
use super::reach::{Ask, Reply};
use super::{Players, lock};
use crate::travel::handle;
use crate::works::Works;

/// The inventories of all players, for commands. Clones share them.
#[derive(Clone, Debug)]
pub struct Carried {
    players: Players,
    works: Works,
    /// Held while groups change, so that no two copies are noted for one change.
    regrouping: Arc<Mutex<()>>,
}

impl Carried {
    pub fn new(players: Players, works: Works) -> Self {
        Self {
            players,
            works,
            regrouping: Arc::default(),
        }
    }

    /// Notes that worlds begin with a copy of what players had in the group. Touches files.
    fn note_copies(&self, all: Vec<(Owner, Copies)>) -> Result<(), Message> {
        for (from, to) in all {
            let modes = Vec::new();
            self.players.note_copy(What::Copy { from, to, modes })?;
        }
        Ok(())
    }

    /// The same for whatever a file or a setting has changed already.
    fn follow(&self, before: &View) {
        let after = self.works.worlds().view();
        if !after.has_inventories || after.groups().is_closed || before.groups().is_closed {
            return;
        }
        if let Err(why) = self.note_copies(left(before, &after)) {
            self.works
                .worlds()
                .tell(Sender::Console, why.tone(Tone::Error));
        }
    }
}

/// The loaded worlds whose players have to have something else now.
fn changed(before: &View, after: &View) -> Vec<World> {
    let own = after.worlds().iter().filter_map(|world| {
        let entry = &world.entry;
        let wants = |view: &View| view.wants_of(&entry.name, &entry.key, entry.identity);
        let Status::Open(number) = world.status else {
            return None;
        };
        (wants(before) != wants(after)).then(|| World(handle(number)))
    });
    own.collect()
}

/// An item as somebody types it: its id, or SNBT.
fn item(typed: &str) -> Result<ItemStack, Message> {
    let made = if typed.starts_with('{') {
        ItemStack::from_snbt(typed)
    } else {
        ItemStack::of(typed, 1)
    };
    let made = made.ok().filter(|stack| !stack.is_empty());
    made.ok_or_else(|| Message::new("inventory.give.no-item").arg(typed))
}

impl Inventories for Carried {
    fn show(&self, viewer: u128, show: Show) {
        let wanted = Wanted {
            player: show.player,
            name: show.name,
            place: Message::text(show.place),
            of: show.of,
            mode: show.mode,
            is_ender_chest: show.is_ender_chest,
            can_change: show.can_change,
        };
        self.players.show(viewer, wanted);
    }

    fn give(&self, gift: Gift, asker: Asker) -> Result<(), Message> {
        let stack = item(&gift.item)?;
        let goods = self.players.goods().and_then(|goods| {
            let Some((_, thing)) = goods.thing(stack)? else {
                return Ok(Vec::new());
            };
            wrap(gift.amount, thing, &mut Hands::new(goods))
        });
        let no_item = |_| Message::new("inventory.give.no-item").arg(&*gift.item);
        let order = Order::Give {
            owner: gift.owner,
            mode: gift.mode,
            goods: goods.map_err(no_item)?,
        };
        let player = gift.player;
        self.players
            .reach(player, Ask::Do(order), move |players, reply| {
                let left = match reply {
                    Ok(Reply::Told(Told::Left(left))) => left,
                    Ok(_) => 0,
                    Err(failed) => {
                        let line = failed_line(&gift.name, failed);
                        return players.0.worlds.tell(asker, line);
                    }
                };
                let line =
                    Message::new("inventory.give.done").arg(gift.amount.saturating_sub(left));
                let line = line.arg(gift.item).arg(gift.name).arg(gift.place);
                players.0.worlds.tell(&asker, line);
                if left > 0 {
                    let line = Message::new("inventory.give.no-room").arg(left);
                    players.0.worlds.tell(asker, line.tone(Tone::Error));
                }
                players.show_again(player, None);
            });
        Ok(())
    }

    fn change_all(&self, who: Who, edit: Edit, asker: Asker) -> Result<(), Message> {
        let (from, of, modes) = match edit {
            Edit::Change(what) => return self.players.change_all(who, what, asker),
            Edit::Copy { from, of, modes } => (from, of, modes),
        };
        let ask = Ask::Gather(of, modes);
        self.players.reach(from, ask, move |players, reply| {
            let (me, told) = (players.clone(), asker.clone());
            let tell = move |line: Message| me.0.worlds.tell(told, line.tone(Tone::Error));
            let sets = match reply {
                Ok(Reply::Sets(sets)) if !sets.is_empty() => sets,
                Ok(_) => return tell(Message::new("inventory.bulk.has-nothing")),
                Err(failed) => return tell(failed_line(&super::dressing::shown(from), failed)),
            };
            let me = players.clone();
            let asked = scheduler::run_async(move || {
                if let Err(why) = me.change_all(who, What::Put(Arc::new(sets)), asker) {
                    tell(why);
                }
            });
            if let Err(why) = asked {
                trouble::note("copying an inventory", &why);
            }
        });
        Ok(())
    }

    fn last_change(&self) -> Option<Arc<Change>> {
        self.players.last_change()
    }

    fn count(&self) -> usize {
        OfflinePlayer::all().map_or(0, |all| all.len())
    }

    fn change_groups(
        &self,
        by: Sender,
        edit: &dyn Fn(&mut View) -> Result<(), Message>,
    ) -> Result<BeforeAndAfter, Message> {
        let _alone = lock(&self.regrouping);
        let worlds = self.works.worlds();
        let before = worlds.view();
        let mut after = View::clone(&before);
        edit(&mut after)?;
        // First, so that nobody comes to a world that has its own again before it has the copy.
        self.note_copies(left(&before, &after))?;
        worlds.change_for(Some(by), |view| {
            let mut next = view.clone();
            edit(&mut next)?;
            *view = next;
            Ok::<_, Message>(())
        })?;
        let after = worlds.view();
        self.players.dress_again(&changed(&before, &after));
        self.players.catch_all_up();
        Ok((before, after))
    }
}

/// Groups and settings can change in the files as well.
impl Files for Carried {
    fn reload(&self) -> Renewed {
        let _alone = lock(&self.regrouping);
        let before = self.works.worlds().view();
        let renewed = self.works.reload();
        self.follow(&before);
        renewed
    }

    fn stored(&self) -> Arc<Settings> {
        self.works.stored()
    }

    fn configure(&self, key: &str, typed: &str) -> Result<Configured, Vec<Problem>> {
        let _alone = lock(&self.regrouping);
        let before = self.works.worlds().view();
        let set = self.works.configure(key, typed);
        self.follow(&before);
        set
    }

    fn settle(
        &self,
        edit: &mut dyn FnMut(&Settings) -> Settings,
    ) -> Result<Vec<String>, Vec<Problem>> {
        let _alone = lock(&self.regrouping);
        let before = self.works.worlds().view();
        let set = self.works.settle(edit);
        self.follow(&before);
        set
    }
}
