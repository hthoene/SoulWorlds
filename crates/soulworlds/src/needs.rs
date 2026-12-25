//! What handlers are for: as soon as a loaded world needs one it is awake, and otherwise it rests.

use soulkit::state::Follow;
use soulkit_server::Wake;
use soulworlds_core::view::{Need, View};

/// The handlers, which follow every change of the worlds.
#[derive(Debug)]
pub struct Handlers(pub Wake<Need>);

impl Follow<View> for Handlers {
    fn before(&self, next: &View) {
        let needs = next.needs();
        self.0.wake(|need| needs.has(need));
    }

    fn after(&self, now: &View) {
        let needs = now.needs();
        self.0.rest(|need| needs.has(need));
    }
}
