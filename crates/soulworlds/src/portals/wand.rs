//! A tool to select a box, for servers without a plugin that keeps selections. Only those who have
//! asked for it since they joined select with it; for all others it is an ordinary item.

use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit_server::sdk::ItemStack;
use soulkit_server::sdk::abi::events::interact;
use soulkit_server::sdk::event::{Event as _, InteractEvent, PlayerInteract};
use soulkit_server::sdk::{
    Concurrent, Key as Id, Load, Owner, Priority, Result, Subscription, Uuid, scheduler,
};
use soulkit_server::trouble;
use soulworlds_core::name::Key;
use soulworlds_core::portal::Selected;

use super::fill::is_main;
use super::{Gates, editor};
use crate::plugin::SoulWorlds;
use crate::server::key_of;

/// The two blocks somebody has clicked, left and right.
#[derive(Debug, Default)]
pub struct Corners([Option<(Key, BlockPos)>; 2]);

impl Corners {
    /// The box between them, if they are in the same world.
    pub fn area(&self) -> Option<Selected> {
        let [Some((world, a)), Some((other, b))] = &self.0 else {
            return None;
        };
        (world == other).then(|| (world.clone(), BlockBox::new(*a, *b)))
    }
}

/// Before everything else, which such a click never reaches.
pub fn register(load: &mut Load<SoulWorlds, Concurrent>) -> Result<Subscription> {
    let clicks = load.on::<PlayerInteract>();
    let clicks = clicks.priority(Priority::LOWEST).ignore_cancelled();
    clicks.handle(|plugin, _, event| {
        plugin.gates.click(event);
        Ok(())
    })
}

impl Gates {
    /// Gives the tool to a player, or says whose there is.
    pub(super) fn wand(&self, player: u128) -> Message {
        if editor(player).is_some() {
            return Message::new("portal.wand.other");
        }
        self.0.clicks.wake(|()| true);
        self.own(player, |own| {
            own.corners.get_or_insert_default();
        });
        let view = self.view();
        let item = view.settings.portals.portal_creation.wand_material.clone();
        let one = Uuid::from_u128(player);
        let given = scheduler::run_on(Owner::of_entity(one), 0, move |ctx| {
            ctx.player(one).give(&ItemStack::of(&item, 1)?)
        });
        if let Err(error) = given {
            trouble::note("giving a player the wand", &error);
        }
        Message::new("portal.wand.given")
    }

    fn click(&self, event: &mut InteractEvent<'_>) {
        let corner = match event.action() {
            interact::LEFT_CLICK_BLOCK => 0,
            interact::USE_ON_BLOCK if is_main(event.hand()) => 1,
            _ => return,
        };
        let player = event.player().to_u128();
        let has_wand = self.own_if_any(player, |own| own.corners.is_some());
        if has_wand != Some(true) {
            return;
        }
        let view = self.view();
        let wand = Id::of(&view.settings.portals.portal_creation.wand_material);
        let is_wand = |kind: Id| wand.is_ok_and(|wand| wand == kind);
        if !event.item().kind().is_ok_and(is_wand) {
            return;
        }
        let Some(world) = key_of(&view, event.world()) else {
            return;
        };
        event.cancel();
        let at = event.pos();
        let at = BlockPos::new(at.x, at.y, at.z);
        self.own(player, |own| {
            let corners = own.corners.get_or_insert_default();
            if let Some(corner) = corners.0.get_mut(corner) {
                *corner = Some((world, at));
            }
        });
        let line = Message::new("portal.wand.corner").arg(corner + 1);
        self.tell(player, line.arg(format!("{}, {}, {}", at.x, at.y, at.z)));
    }
}
