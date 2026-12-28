//! What the pages ask the server.

use std::sync::Arc;

use soulkit::command::Caller;
use soulkit::message::Message;
use soulkit_server::Soon;
use soulkit_server::api::Gate;
use soulkit_server::sdk::Player;
use soulworlds_commands::SoulWorlds as Commands;
use soulworlds_core::name::Key;
use soulworlds_core::store::Written;
use soulworlds_core::view::View;

use super::Ground;
use crate::offer::Outside;
use crate::opened::number;
use crate::orders::Orders;
use crate::travel::may;
use crate::works::Works;

/// The real worlds and players.
#[derive(Debug)]
pub struct Server {
    outside: Outside,
    works: Works,
    gate: Arc<Gate>,
}

impl Server {
    pub fn new(outside: &Outside, works: &Works, gate: &Arc<Gate>) -> Self {
        Self {
            outside: outside.clone(),
            works: works.clone(),
            gate: Arc::clone(gate),
        }
    }
}

impl Ground for Server {
    fn view(&self) -> Arc<View> {
        self.outside.worlds().view()
    }

    fn written(&self) -> Written {
        self.outside.worlds().written()
    }

    fn saving(&self) -> &Soon {
        self.outside.worlds().saving()
    }

    fn with<R>(&self, run: impl FnOnce(&dyn Caller<Commands>) -> R) -> R {
        run(&self.outside.call(None))
    }

    fn may(&self, player: u128, node: &str) -> bool {
        may(player, node)
    }

    fn players_in(&self, world: &Key) -> usize {
        let view = self.view();
        let open = view.get(world).and_then(|world| world.status.number());
        let all = Player::positions().unwrap_or_default().into_iter();
        all.filter(|at| Some(number(at.world)) == open).count()
    }

    fn say(&self, message: &Message) -> String {
        self.outside.for_panel(message)
    }

    fn orders(&self) -> &Orders {
        self.works.orders()
    }

    fn most_orders(&self) -> usize {
        self.gate.most_open_orders()
    }
}
