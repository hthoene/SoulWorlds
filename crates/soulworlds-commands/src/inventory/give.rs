//! `/worlds inventories give`: puts new items into the inventory a player has in a world.

use soulkit::arguments;
use soulkit::command::kind::{Whole, Word};
use soulkit::command::players::{Everyone, PlayerNames, SomePlayers};
use soulkit::command::{Optional, Or, Required};
use soulkit::message::Message;
use soulworlds_core::group::{Mode, Share};

use super::kinds::{OneMode, OnePlace, Place};
use super::{check_modes, nothing_meant};
use crate::seen::asker;
use crate::{Command, Gift, SoulWorlds, WORLDS};

/// A full inventory of 64 each.
const MOST: u32 = 36 * 64;

arguments! {
    struct Input for SoulWorlds {
        player: PlayerNames = Required(SomePlayers(Everyone::No, 1)),
        place: Place = Required(OnePlace),
        mode: Option<Mode> = Optional(OneMode),
        item: String = Required(Word),
        amount: u32 = Or(Whole(1, MOST), "1"),
    }
}

pub const COMMAND: Command = Command::new(
    &["inventories give", "inv give"],
    "soulworlds.inventories.give",
    |given, call| {
        let given = Input::read(given)?;
        check_modes(call, given.mode.as_slice())?;
        let mut own = given.place.of.iter();
        let own = own.find(|(_, shares)| shares.has(Share::InventoryContents));
        let Some((owner, _)) = own.copied() else {
            let line = Message::new("inventory.not-kept").arg(given.place.name);
            return Err(line.into());
        };
        let asker = asker(call.caller());
        given.player.look_up(call.caller(), move |players, caller| {
            let player = players.known.first().ok_or_else(nothing_meant)?;
            let gift = Gift {
                player: player.id,
                name: player.shown(),
                place: given.place.name,
                owner,
                mode: given.mode,
                item: given.item,
                amount: given.amount,
            };
            caller.own().inventories.give(gift, asker)?;
            Ok(Vec::new().into())
        })
    },
)
.within(&WORLDS)
.text("inventory.give")
.takes(Input::PARAMS);
