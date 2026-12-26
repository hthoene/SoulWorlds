//! What SoulWorlds offers other plugins. `soulworlds-api` describes it for them.
//!
//! | File | For |
//! |---|---|
//! | here | the questions and events, which cost one look while nobody listens |
//! | `claims` | worlds other plugins look after themselves |
//! | `placeholders` | `%soulworlds_…%` |

mod claims;
mod placeholders;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_api::{Reason, Refused};
use soulkit_server::api::{BothForms, Extensions, Gate, offer};
use soulkit_server::sdk::{Concurrent, Ctx, Load, Owner, Result, scheduler};
use soulkit_server::trouble;
use soulworlds_api as api;
use soulworlds_core::outside::{Lines, Questions, changes};
use soulworlds_core::view::View;

use crate::plugin::SoulWorlds;
use crate::worlds::Worlds;

/// How long work on a world waits for what other plugins say.
pub const PATIENCE: Duration = Duration::from_secs(5);
/// The same in ticks.
const PATIENCE_TICKS: u64 = PATIENCE.as_secs() * 20;
/// So many events are told in one tick.
const TOLD: usize = 200;

/// The events and open questions. Clones share them.
#[derive(Clone, Debug)]
pub struct Others {
    ask: BothForms<api::Asked>,
    /// What becomes of worlds.
    pub world: BothForms<api::WorldChanged>,
    property: BothForms<api::PropertyChanged>,
    /// Who has arrived somewhere.
    pub travel: BothForms<api::Travelled>,
    /// What portals have done.
    pub portal: BothForms<api::PortalUsed>,
    /// Who has other things now.
    pub inventory: BothForms<api::Dressed>,
    questions: Arc<Mutex<Questions>>,
}

/// What is done after a question: with why it was refused, if it was.
type Then = Box<dyn FnOnce(Option<Message>) + Send>;

/// The player somebody is.
pub const fn player(sender: Sender) -> Option<u128> {
    match sender {
        Sender::Player(id) => Some(id),
        _ => None,
    }
}

impl Others {
    /// Belongs into `load`.
    pub fn new() -> Result<Self> {
        Ok(Self {
            ask: BothForms::new(&api::ASK)?,
            world: BothForms::new(&api::WORLD)?,
            property: BothForms::new(&api::PROPERTY)?,
            travel: BothForms::new(&api::TRAVEL)?,
            portal: BothForms::new(&api::PORTAL)?,
            inventory: BothForms::new(&api::INVENTORY)?,
            questions: Arc::default(),
        })
    }

    fn questions(&self) -> MutexGuard<'_, Questions> {
        self.questions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The question, for commands, which ask it themselves.
    pub const fn question(&self) -> BothForms<api::Asked> {
        self.ask
    }

    /// Whether somebody wants to be asked.
    pub fn are_asked(&self) -> bool {
        self.ask.is_heard()
    }

    /// The number of a new question, if somebody wants to be asked.
    pub fn open(&self) -> Option<u64> {
        self.are_asked().then(|| self.questions().open())
    }

    /// The question is over. Answers why it was refused, if it was.
    pub fn close(&self, number: u64) -> Message {
        self.questions().close(number)
    }

    /// Asks on this thread. Answers why it is refused, if it is.
    pub fn refuse(&self, ctx: &Ctx<'_>, lines: impl FnOnce(u64) -> Lines) -> Option<Message> {
        let number = self.open()?;
        let is_refused = self.ask.tell(ctx, lines(number).as_str());
        let why = self.close(number);
        is_refused.then_some(why)
    }

    /// Asks beside the tick and goes on with the answer, or without one if nobody gives it in time:
    /// `late` is called then.
    pub fn refuse_beside(
        &self,
        lines: impl FnOnce(u64) -> Lines + Send + 'static,
        late: impl FnOnce() + Send + 'static,
        then: impl FnOnce(Option<Message>) + Send + 'static,
    ) {
        let then: Then = Box::new(then);
        let then = Arc::new(Mutex::new(Some(then)));
        // Only the first one gets it.
        let take = |then: &Mutex<Option<Then>>| {
            let mut then = then.lock().unwrap_or_else(PoisonError::into_inner);
            then.take()
        };
        let (me, first) = (self.clone(), Arc::clone(&then));
        let asked = scheduler::run_on(Owner::Background, 0, move |ctx| {
            let refused = me.refuse(ctx, lines);
            if let Some(then) = take(&first) {
                then(refused);
            }
            Ok(())
        });
        let waits = asked.and_then(|_| {
            let then = Arc::clone(&then);
            scheduler::run_on(Owner::Background, PATIENCE_TICKS, move |_| {
                if let Some(then) = take(&then) {
                    late();
                    then(None);
                }
                Ok(())
            })
        });
        if let Err(error) = waits {
            // The server is stopping, or nobody has been asked.
            trouble::note("asking other plugins", &error);
            if let Some(then) = take(&then) {
                then(None);
            }
        }
    }

    /// Whether somebody hears of changed properties.
    pub fn hear_properties(&self) -> bool {
        self.property.is_heard()
    }

    /// Tells what is different in the properties of worlds, a moment later and little by little.
    pub fn tell_changes(&self, old: &View, new: &View, by: Option<Sender>) {
        let mut all = changes(old, new, by.and_then(player)).into_iter();
        for ticks in 0.. {
            let some: Vec<_> = all.by_ref().take(TOLD).collect();
            if some.is_empty() {
                return;
            }
            let event = self.property;
            let told = scheduler::run_on(Owner::Global, ticks, move |ctx| {
                for lines in &some {
                    event.tell(ctx, lines.as_str());
                }
                Ok(())
            });
            if let Err(error) = told {
                return trouble::note("telling other plugins an event", &error);
            }
        }
    }
}

/// Offers the functions, answers placeholders and hears which worlds others look after, which is the
/// answer. Belongs into `load`.
pub fn register(
    load: &mut Load<SoulWorlds, Concurrent>,
    worlds: &Worlds,
) -> Result<Extensions<api::Adds>> {
    placeholders::register(worlds)?;
    let known = worlds.clone();
    let gate = Gate::new(
        move || Arc::clone(&known.view().settings),
        |settings| &settings.api,
    );
    let others = worlds.others().clone();
    offer(load, "soulworlds", api::VERSION, &gate)
        .function(&api::REFUSE, move |_, _, call, why| {
            let plugin = call.caller();
            let is_open = others.questions().explain(why.ask, plugin, &why.text);
            if is_open {
                Ok(())
            } else {
                let what = format!("open question {}", why.ask);
                Err(Refused::new(Reason::NotFound, format!("there is no {what}")).into())
            }
        })
        .register()?;
    claims::listen(load, worlds, &gate)
}
