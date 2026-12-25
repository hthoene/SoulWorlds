//! Players who had to leave a world for a moment, and come back once it is there again.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use soulkit_server::sdk::{Location, Owner, Player, Result, World, error, scheduler};
use soulkit_server::trouble;
use soulworlds_core::name::Key;
use soulworlds_core::work::Back;

use super::lock;
use super::server::players_in;
use crate::folders::MAIN;

/// How long a world may take to come. Whoever has waited longer does something else by now.
const LONGEST: Duration = Duration::from_secs(60);

/// Who was sent out of which world.
#[derive(Debug, Default)]
pub struct Away(Mutex<HashMap<Key, Group>>);

#[derive(Debug, Default)]
struct Group {
    who: Vec<(Player, Option<Location>)>,
    /// Where they come back to and until when, once that is known.
    back: Option<(Back, Duration)>,
}

impl Away {
    /// Remembers who is in a world now, because all have to leave.
    pub fn note(&self, key: &Key) {
        let place = |player: Player| player.position().ok();
        let place = |player| {
            place(player).map(|at| Location {
                world: at.world,
                pos: at.pos,
                yaw: at.yaw,
                pitch: at.pitch,
            })
        };
        let who = players_in(key).map(|player| (player, place(player)));
        let who = who.collect();
        lock(&self.0).insert(key.clone(), Group { who, back: None });
    }

    /// The operation that has sent them away has ended.
    pub fn over(&self, key: &Key, back: Back, now: Duration) {
        let mut all = lock(&self.0);
        if back == Back::Nowhere {
            all.remove(key);
        } else if let Some(group) = all.get_mut(key) {
            group.back = Some((back, now + LONGEST));
        }
        all.retain(|_, group| group.back.is_none_or(|(_, until)| now < until));
    }

    /// The world is open. Whoever is still where they were sent to comes back.
    pub fn come_back(&self, key: &Key, world: World, now: Duration) {
        let mut all = lock(&self.0);
        // Without it, the operation is still at work.
        let is_due = |group: &&mut Group| group.back.is_some();
        let Some(group) = all.get_mut(key).filter(is_due).map(std::mem::take) else {
            return;
        };
        all.remove(key);
        drop(all);
        let Some((back, until)) = group.back.filter(|_| !group.who.is_empty()) else {
            return;
        };
        if now < until
            && let Err(why) = send(world, group.who, back)
        {
            trouble::note("bringing players back", &why);
            error!("players do not come back to {}: {why}", key.as_str());
        }
    }
}

fn send(world: World, who: Vec<(Player, Option<Location>)>, back: Back) -> Result<()> {
    let main = World::find(MAIN)?;
    scheduler::run_on(Owner::World(world.0), 0, move |ctx| {
        let spawn = ctx.world(world.0).spawn_point()?;
        for (player, place) in who {
            // They may have left, or gone elsewhere.
            if player.info().is_ok_and(|info| info.world == main.0) {
                let place = place.filter(|_| back == Back::Place);
                let to = place.map_or(spawn, |place| Location {
                    // It has another number now.
                    world: world.0,
                    ..place
                });
                player.move_to(&to)?;
            }
        }
        Ok(())
    })?;
    Ok(())
}
