//! Portals of the game that may not be lit or completed. Those that travellers make on the other side
//! stay possible, or they would be stuck.

use std::cell::Cell;

use soulkit::command::Sender;
use soulkit::message::{Message, Tone};
use soulkit_server::Wake;
use soulkit_server::sdk::abi::events::portal_kind;
use soulkit_server::sdk::event::{BlockIgnite, Event as _, ItemRef, PlayerInteract, PortalCreate};
use soulkit_server::sdk::{Concurrent, Key, Load, Result, Uuid, WorldHandle, raw};
use soulworlds_core::view::{Need, Rule};

use crate::opened::number;
use crate::plugin::SoulWorlds;

thread_local! {
    /// Who has just lit a fire. The portal it makes comes during the same call and names nobody.
    static LIT: Cell<Option<(Uuid, WorldHandle)>> = const { Cell::new(None) };
}

pub fn register(load: &mut Load<SoulWorlds, Concurrent>, wake: &mut Wake<Need>) -> Result<()> {
    let fires = load
        .on::<BlockIgnite>()
        .ignore_cancelled()
        .handle(|_, _, event| {
            let player = event.player();
            LIT.set((!player.is_nil()).then_some((player, event.world())));
            Ok(())
        })?;
    wake.add(Need::Lighting, fires);
    let portals = load
        .on::<PortalCreate>()
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            let lit = LIT.take();
            let is_lit = event.entity().is_nil() && event.kind() == portal_kind::NETHER;
            if is_lit && plugin.has(event.world(), Rule::NoNetherPortals) {
                event.cancel();
                if let Some((player, _)) = lit.filter(|(_, world)| *world == event.world()) {
                    refuse(plugin, player, event.world(), "rule.portal.no-nether");
                }
            }
            Ok(())
        })?;
    wake.add(Need::Lighting, portals);
    let eyes = load
        .on::<PlayerInteract>()
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            if plugin.has(event.world(), Rule::NoEndPortals)
                && is_eye(event.item())
                && is_frame(event.state())
            {
                event.cancel();
                refuse(plugin, event.player(), event.world(), "rule.portal.no-end");
            }
            Ok(())
        })?;
    wake.add(Need::Lighting, eyes);
    Ok(())
}

fn is_eye(item: ItemRef<'_>) -> bool {
    let name = item.kind().and_then(Key::name);
    name.is_ok_and(|name| name == "minecraft:ender_eye")
}

fn is_frame(state: u32) -> bool {
    let text = raw::blocks::state_text(state);
    text.is_ok_and(|text| text.starts_with("minecraft:end_portal_frame"))
}

fn refuse(plugin: &SoulWorlds, player: Uuid, world: WorldHandle, why: &'static str) {
    let view = plugin.worlds.view();
    let name = view.at(number(world)).map(|world| world.entry.name.clone());
    let why = Message::new(why).arg(name.as_deref().unwrap_or_default());
    plugin
        .worlds
        .tell(Sender::Player(player.to_u128()), why.tone(Tone::Error));
}
