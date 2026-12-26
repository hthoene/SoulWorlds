//! What a panel shows and changes: worlds and what can be done with them, those that are gone and can
//! come back, portals, groups for inventories, and the settings. Each change runs the commands
//! somebody would type for it, so permissions, checks and questions are the same.
//!
//! | File | For |
//! |---|---|
//! | `object` | a thing of a page as values, and their fields |
//! | `change` | makes things what they shall be, by lines of `/worlds` on a copy that counts as a whole |
//! | `press` | the buttons, and work that goes on after one was pressed |
//! | `worlds`, `kept`, `portals`, `groups` | the pages with these |
//! | `settings` | the page with `config.toml` |
//! | `server` | the real server behind all of that |

mod change;
mod groups;
mod kept;
mod object;
mod portals;
mod press;
mod server;
mod settings;
#[cfg(test)]
mod tests;
mod worlds;

use std::sync::{Arc, Mutex, PoisonError};

use soulkit::message::Message;
use soulkit_api::panel::{Asks, News};
use soulkit_api::{Reason, Refused};
use soulkit_server::Soon;
use soulkit_server::api::Gate;
use soulkit_server::panel::{Asker, Pages, Panel};
use soulkit_server::sdk::{Concurrent, Load, Result, Uuid};
use soulworlds_commands::SoulWorlds as Commands;
use soulworlds_core::name::Key;
use soulworlds_core::named::{All, Named};
use soulworlds_core::store::Written;
use soulworlds_core::view::View;

use super::Outside;
use crate::orders::Orders;
use crate::plugin::SoulWorlds;
use crate::works::Works;
use server::Server;
use settings::Rules;

/// If more things of a page change at once, only the page is told.
const TOLD: usize = 100;

/// Where the worlds are, and who the people. A test has no server.
pub trait Ground: Send + Sync + 'static {
    /// The worlds as they are.
    fn view(&self) -> Arc<View>;
    /// The worlds as their file has them.
    fn written(&self) -> Written;
    /// What writes them.
    fn saving(&self) -> &Soon;
    /// Runs something with the server as commands see it at this moment.
    fn with<R>(&self, run: impl FnOnce(&dyn soulkit::command::Caller<Commands>) -> R) -> R;
    /// Whether a player in the game has a permission.
    fn may(&self, player: u128, node: &str) -> bool;
    /// How many players are in a world.
    fn players_in(&self, world: &Key) -> usize;
    /// A message as English text.
    fn say(&self, message: &Message) -> String;
    /// What was ordered.
    fn orders(&self) -> &Orders;
    /// How many orders of one plugin may be open.
    fn most_orders(&self) -> usize;
}

/// The person behind a request: the player, or `None` for who needs no permission here: the console,
/// and an agent, whose rights the plugin that lets it in has checked.
fn person<G: Ground>(ground: &G, who: &Asker) -> std::result::Result<Option<u128>, Refused> {
    match (&who.person.kind, who.person.player) {
        (Asks::Console | Asks::Agent, _) => Ok(None),
        (Asks::Player, Some(player)) if is_online(ground, player.to_u128()) => {
            Ok(Some(player.to_u128()))
        }
        (Asks::Player, Some(_)) => {
            let text = "your permissions are only known while you are in the game: join, and try it \
                        again";
            Err(Refused::new(Reason::Offline, text))
        }
        _ => {
            let text = "worlds are changed by players in the game, by agents and by the console";
            Err(Refused::new(Reason::NotAllowed, text))
        }
    }
}

fn is_online<G: Ground>(ground: &G, player: u128) -> bool {
    ground.with(|caller| caller.players().iter().any(|one| one.id == player))
}

/// Whether somebody may see what this command shows. Of whoever is not in the game nobody knows it
/// here; the panel does.
fn may_see<G: Ground>(ground: &G, who: &Asker, node: &str) -> bool {
    let is_player = who.person.kind == Asks::Player;
    let player = who.person.player.filter(|_| is_player);
    let player = player.map(Uuid::to_u128);
    let player = player.filter(|player| is_online(ground, *player));
    player.is_none_or(|player| ground.may(player, node))
}

/// All pages.
fn panel<G: Ground>(ground: &Arc<G>, rules: &Rules) -> Pages {
    let (said, far, followed) = (Arc::clone(ground), Arc::clone(ground), rules.clone());
    Panel::new("soulworlds")
        .then(move || followed.follow())
        .words(move |message| said.say(message))
        .works(move |plugin, order| press::far(&*far, plugin, &order.id))
        .table(worlds::page(ground))
        .table(kept::page(ground))
        .table(portals::page(ground))
        .table(groups::page(ground))
        .settings(settings::page(rules))
        .pages()
}

/// Offers the pages. Belongs into `load`.
pub fn register(
    load: &mut Load<SoulWorlds, Concurrent>,
    outside: &Outside,
    works: &Works,
    gate: &Arc<Gate>,
) -> Result<()> {
    let server = Arc::new(Server::new(outside, works, gate));
    let pages = panel(&server, &Rules::new(works));
    pages.offer(load, gate)?;
    let last = Mutex::new(outside.worlds().view());
    outside.worlds().follow(move |new| {
        let new = Arc::new(new.clone());
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        let old = std::mem::replace(&mut *last, Arc::clone(&new));
        drop(last);
        for (page, names) in changed(&old, &new) {
            if names.len() > TOLD {
                pages.changed(News::new(page));
                continue;
            }
            for name in names {
                let mut news = News::new(page);
                news.object = Some(name);
                pages.changed(news);
            }
        }
    });
    Ok(())
}

/// The things of each page that are other ones now, have come or have gone.
fn changed(old: &View, new: &View) -> [(&'static str, Vec<String>); 4] {
    fn names<T: Named>(old: &All<T>, new: &All<T>) -> Vec<String> {
        let gone_or_other = |one: &All<T>, other: &All<T>| {
            let all = one.all().iter();
            let all = all.filter(|a| !other.all().iter().any(|b| Arc::ptr_eq(a, b)));
            all.map(|one| one.name().to_owned()).collect::<Vec<_>>()
        };
        let mut names = gone_or_other(old, new);
        names.extend(gone_or_other(new, old));
        names.sort_unstable();
        names.dedup();
        names
    }
    let mut worlds = Vec::new();
    for (one, other) in [(old, new), (new, old)] {
        let all = one.worlds().iter().filter(|world| {
            other.get(&world.entry.key).is_none_or(|other| {
                !Arc::ptr_eq(&other.entry, &world.entry) || other.status != world.status
            })
        });
        worlds.extend(all.map(|world| world.entry.key.as_str().to_owned()));
    }
    worlds.sort_unstable();
    worlds.dedup();
    let numbers = |of: &View| -> Vec<_> { of.kept.all().iter().map(|one| one.number).collect() };
    let (before, now) = (numbers(old), numbers(new));
    let other = before.iter().filter(|number| !now.contains(number));
    let other = other.chain(now.iter().filter(|number| !before.contains(number)));
    [
        (worlds::PAGE, worlds),
        (kept::PAGE, other.map(ToString::to_string).collect()),
        (portals::PAGE, names(old.portals(), new.portals())),
        (groups::PAGE, names(old.groups(), new.groups())),
    ]
}
