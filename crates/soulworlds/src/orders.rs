//! Work that other plugins have ordered, or somebody on a page of a panel: what is open, and how the
//! rest has ended. An end is on the disk before anybody hears of it.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use soulkit::files::Problem;
use soulkit::folders::RealDisk;
use soulkit_api::{Reason, Refused};
use soulkit_server::api::Tell;
use soulkit_server::sdk::{Ctx, Uuid};
use soulworlds_api as api;
use soulworlds_core::work::order::{Ended, Ends, How, Order};
use soulworlds_core::work::{Far, Places};

/// The orders. Clones share them.
#[derive(Clone, Debug)]
pub struct Orders(Arc<Shared>);

#[derive(Debug)]
struct Shared {
    done: Tell<api::Done>,
    state: Mutex<State>,
    /// Held while the file is written, so that none of two ends is lost.
    writing: Mutex<()>,
}

#[derive(Debug, Default)]
struct State {
    ends: Ends,
    open: Vec<Open>,
    /// Before that nobody knows what an earlier run has left.
    is_read: bool,
}

#[derive(Debug)]
struct Open {
    order: Arc<Order>,
    is_running: bool,
    /// How far its copy is, while it makes one.
    far: Option<Far>,
}

/// How far an order is.
#[derive(Clone, Debug)]
pub enum Standing {
    /// The file is not read yet.
    Unread,
    /// Nobody has given it, or that is long ago.
    Unknown,
    Waiting,
    /// How far its copy is, while it makes one.
    Running(Option<Far>),
    Ended(Arc<Ended>),
}

impl State {
    fn standing(&self, plugin: &str, id: u128) -> Standing {
        // An intent can have outlived the end of its order, which is noted again then.
        if let Some(open) = self.open.iter().find(|open| open.order.is(plugin, id)) {
            return if open.is_running {
                Standing::Running(open.far)
            } else {
                Standing::Waiting
            };
        }
        match self.ends.find(plugin, id) {
            Some(ended) => Standing::Ended(Arc::clone(ended)),
            None if self.is_read => Standing::Unknown,
            None => Standing::Unread,
        }
    }
}

impl Default for Orders {
    fn default() -> Self {
        Self(Arc::new(Shared {
            done: Tell::new(api::ENDED),
            state: Mutex::default(),
            writing: Mutex::default(),
        }))
    }
}

impl Orders {
    fn state(&self) -> MutexGuard<'_, State> {
        let state = self.0.state.lock();
        state.unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads how earlier ones have ended. `left`: those whose work goes on. Touches files.
    pub fn read<'a>(
        &self,
        places: &Places,
        left: impl IntoIterator<Item = &'a Arc<Order>>,
    ) -> Vec<Problem> {
        let (ends, problems) = Ends::read(&RealDisk, places);
        let left = left.into_iter().map(|order| Open {
            order: Arc::clone(order),
            is_running: false,
            far: None,
        });
        *self.state() = State {
            ends,
            open: left.collect(),
            is_read: true,
        };
        problems
    }

    pub fn standing(&self, plugin: &str, id: u128) -> Standing {
        self.state().standing(plugin, id)
    }

    /// Takes an order, unless it is there already. `most` of a plugin can be open.
    pub fn take(&self, order: &Arc<Order>, most: usize) -> Result<Standing, Refused> {
        let mut state = self.state();
        let before = state.standing(&order.plugin, order.id);
        match before {
            Standing::Unread => {
                let text = "SoulWorlds is starting: try it again in a moment";
                return Err(Refused::new(Reason::Closed, text));
            }
            Standing::Unknown => {}
            _ => return Ok(before),
        }
        let of_plugin = |open: &&Open| open.order.plugin == order.plugin;
        let open = state.open.iter().filter(of_plugin).count();
        if open >= most {
            let text = format!("{open} orders are open, at most {most} may be");
            let most = u64::try_from(most).unwrap_or(u64::MAX);
            return Err(Refused::new(Reason::Limit, text).with("limit", most));
        }
        state.open.push(Open {
            order: Arc::clone(order),
            is_running: false,
            far: None,
        });
        Ok(Standing::Unknown)
    }

    /// It has begun nothing and is as if nobody had given it.
    pub fn forget(&self, order: &Order) {
        self.state().open.retain(|open| *open.order != *order);
    }

    pub fn runs(&self, order: &Order) {
        let mut state = self.state();
        let mut open = state.open.iter_mut();
        if let Some(open) = open.find(|open| *open.order == *order) {
            open.is_running = true;
        }
    }

    /// How far the copy of an order is; `None` while it makes none.
    pub fn copies(&self, order: &Order, far: Option<Far>) {
        let mut state = self.state();
        let mut open = state.open.iter_mut();
        if let Some(open) = open.find(|open| *open.order == *order) {
            open.far = far;
        }
    }

    pub fn is_open(&self, order: &Order) -> bool {
        self.state().open.iter().any(|open| *open.order == *order)
    }

    /// It is over. When this answers, that is on the disk, and others hear of it. Touches files.
    pub fn end(
        &self,
        places: &Places,
        order: &Arc<Order>,
        (how, why): (How, Option<String>),
    ) -> io::Result<()> {
        let ended = Arc::new(Ended {
            order: Arc::clone(order),
            how,
            why: why.map(Into::into),
        });
        let writing = self.0.writing.lock();
        let _one = writing.unwrap_or_else(PoisonError::into_inner);
        let ends = self.state().ends.with(Arc::clone(&ended));
        ends.write(&RealDisk, places)?;
        let mut state = self.state();
        state.ends = ends;
        state.open.retain(|open| *open.order != **order);
        drop(state);
        self.0.done.add(done(&ended));
        Ok(())
    }

    /// Tells what has not been told. In `disable`.
    pub fn finish(&self, ctx: &Ctx<'_>) {
        self.0.done.finish(ctx);
    }
}

/// The end of an order for the plugin that gave it.
pub fn done(ended: &Ended) -> api::Done {
    let order = &*ended.order;
    api::Done::new(
        (Uuid::from_u128(order.id), order.plugin.to_string()),
        (api::Deed::from(&*order.work), order.world.to_string()),
        api::End::from(ended.how.word()),
        ended.why.as_deref().map(str::to_owned),
    )
}
