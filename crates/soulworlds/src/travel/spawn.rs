//! Another spawn for a world.

use soulkit::message::{Message, Tone};
use soulkit::place::{Footing, Search, Wish, find};
use soulkit_server::sdk::{Ctx, Location, Result, Vec3, World};
use soulkit_server::travel::Land;
use soulkit_server::worlds;
use soulworlds_commands::{Asker, coordinates};
use soulworlds_core::access;
use soulworlds_core::destination::Place;

use super::{Door, Journeys};

impl Journeys {
    /// Looks at the place as soon as its chunk is there, and makes it the spawn.
    pub(super) fn move_spawn(&self, place: Place, asker: Asker) {
        let view = self.view();
        let Door::Open(world) = Self::door(&view, &place.world) else {
            let name = access::name(&view, &place.world);
            let line = Message::new("travel.not-loaded").arg(name);
            return self.tell(asker, line.tone(Tone::Error));
        };
        let [x, y, z] = place.at;
        let to = Location {
            world: world.0,
            pos: Vec3 { x, y, z },
            yaw: place.yaw,
            pitch: place.pitch,
        };
        let block = worlds::block(to.pos);
        let (me, told) = (self.clone(), asker.clone());
        let asked = world.request_chunk(block.x >> 4, block.z >> 4, true, move |ctx| {
            if let Err(error) = me.put_spawn(ctx, world, &place, &to, &asker) {
                me.failed(&asker, &error);
            }
            Ok(())
        });
        if let Err(error) = asked {
            self.failed(&told, &error);
        }
    }

    fn failed(&self, asker: &Asker, error: &soulkit_server::sdk::Error) {
        let line = Message::new("travel.failed").arg(error.to_string());
        self.tell(asker, line.tone(Tone::Error));
    }

    fn put_spawn(
        &self,
        ctx: &Ctx<'_>,
        world: World,
        place: &Place,
        to: &Location,
        asker: &Asker,
    ) -> Result<()> {
        ctx.world(world.0).set_spawn_point(to)?;
        let block = worlds::block(to.pos);
        let wish = Wish {
            x: block.x,
            y: Some(block.y),
            z: block.z,
        };
        let here = Search {
            across: 0,
            up_down: 0,
            footing: Footing::Safe,
        };
        let is_safe = find(&Land::new(ctx, world), wish, here).is_some();
        let view = self.view();
        let known = view.get(&place.world);
        let is_adjusted = known.is_some_and(|world| world.entry.properties.respawn.adjust_spawn);
        let name = access::name(&view, &place.world);
        let line = Message::new("travel.setspawn.done").arg(name);
        self.tell(asker, line.arg(coordinates(place.at)));
        if !is_safe && is_adjusted {
            self.0.worlds.change(|view| {
                view.edit(&place.world, |entry| {
                    entry.properties.respawn.adjust_spawn = false;
                })
            });
            self.tell(asker, Message::new("travel.setspawn.unsafe"));
        }
        Ok(())
    }
}
