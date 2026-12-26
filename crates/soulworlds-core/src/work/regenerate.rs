//! A world that is made anew and stays the same one for everybody.

use soulkit::message::Message;

use super::delete::{check_configured, check_going};
use super::displace::Displace;
use super::load::unknown;
use super::spot::{BORDER, RULES};
use super::{
    Around, Back, Did, Ending, Found, Kind, Loaded, Opening, Operation, Place, Resets, Spawn, Spot,
    Step, Unload, Until, Weight, cannot_open,
};
use crate::belongings::Belongings;
use crate::fields::{Fields, NotRead};
use crate::kept::{Kept, Reason};
use crate::name::Key;
use crate::outside::{Deed, What, World};
use crate::view::View;
use crate::world::Entry;
use crate::world::property::Properties;

pub(super) const KIND: Kind = Kind {
    word: "regenerate",
    read: Some(|fields| Ok(Box::new(Regenerate::read(fields)?))),
    #[cfg(test)]
    cases: tests::cases,
};

/// The seed of the new terrain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewSeed {
    /// That of the old one.
    Same,
    /// This one.
    Of(i64),
}

/// Makes a world anew. What it was is kept.
#[derive(Clone, Debug)]
pub struct Regenerate {
    unload: Unload,
    seed: NewSeed,
    resets: Resets,
    /// Known once it has begun.
    plan: Option<Box<Plan>>,
}

#[derive(Clone, Debug)]
struct Plan {
    displace: Displace,
    /// The world as it will be.
    entry: Entry,
    spawn: Option<Spawn>,
}

impl Regenerate {
    /// Makes the world anew that is unloaded so.
    pub const fn new(unload: Unload, seed: NewSeed, resets: Resets) -> Self {
        Self {
            unload,
            seed,
            resets,
            plan: None,
        }
    }

    fn read(fields: &Fields) -> Result<Self, NotRead> {
        let displace = Displace::read(fields)?;
        let entry = fields.entry("world")?;
        Ok(Self {
            unload: Unload::new(entry.key.clone(), &entry.name, super::People::Stay),
            // It stands in the entry.
            seed: NewSeed::Same,
            resets: Resets::read(fields)?,
            plan: Some(Box::new(Plan {
                displace,
                entry,
                spawn: Spawn::read(fields)?,
            })),
        })
    }

    /// The new world comes to where the server makes new ones, wherever the old one lay.
    fn new_home(&self) -> Spot {
        Spot::Home {
            key: self.key().clone(),
            is_own: false,
        }
    }

    fn open(plan: &Plan) -> Step {
        Step::Open(Opening {
            is_old: false,
            spawn: plan.spawn,
            ..Opening::old(&plan.entry)
        })
    }
}

impl Operation for Regenerate {
    fn kind(&self) -> &'static Kind {
        &KIND
    }

    fn key(&self) -> &Key {
        self.unload.key()
    }

    fn spots(&self) -> Vec<Spot> {
        let plan = self.plan.iter();
        plan.map(|plan| plan.displace.spot()).collect()
    }

    fn keeps(&self) -> Option<&Kept> {
        self.plan.as_ref().map(|plan| &plan.displace.kept)
    }

    fn deed(&self, view: &View) -> Deed {
        Deed {
            kept: self.keeps().map(|kept| kept.number),
            ..Deed::new(What::Regenerate, World::of(view, self.key()))
        }
    }

    fn weight(&self) -> Weight {
        Weight::Heavy
    }

    fn check(&self, view: &View) -> Result<(), Message> {
        check_going(view, &self.unload)
    }

    fn prepare(&mut self, around: &Around<'_>, view: &View) -> Result<(), Message> {
        check_configured(around, self.key())?;
        let world = view
            .get(self.key())
            .ok_or_else(|| unknown(self.unload.name()))?;
        let old = &world.entry;
        let unload = self.unload.clone();
        let mut displace = Displace::new(around, view, unload, old, Reason::Regenerated)?;
        // They stay with the world, which stays the same one.
        displace.kept.belongings = Belongings::default();
        let (folder, identity) = around.movable(self.key(), &old.name)?;
        let mut entry = Entry::clone(old);
        // The folder knows better than the file.
        entry.identity = old.identity.or(identity);
        if self.resets.config {
            entry.properties = Properties::default();
        }
        let same = old.seed.or_else(|| around.seed_of(self.key(), &folder));
        let mut spawn = None;
        entry.seed = Some(match self.seed {
            NewSeed::Of(seed) => seed,
            NewSeed::Same => {
                spawn = around.spawn_of(self.key(), &folder);
                same.ok_or_else(|| Message::new("work.regen.no-seed"))?
            }
        });
        self.plan = Some(Box::new(Plan {
            displace,
            entry,
            spawn,
        }));
        Ok(())
    }

    fn before_open(&self, view: &mut View) {
        if let Some(plan) = &self.plan {
            view.put(plan.entry.clone());
        }
    }

    fn back(&self) -> Back {
        Back::Spawn
    }

    fn has_new_spawn(&self) -> bool {
        true
    }

    fn next(&self, found: &Found) -> Step {
        let (Some(plan), Some(there)) = (&self.plan, found.spots.first()) else {
            return Step::End(Ending::Failed(unknown(self.unload.name())));
        };
        let displace = &plan.displace;
        if let Some(why) = &found.failed {
            let has_new = *there != Place::Empty && found.place != Place::Empty;
            if has_new && found.is_resumed && matches!(found.place, Place::World { .. }) {
                // The server may have died after somebody had built there. The old one is kept.
                return Step::End(Ending::Unopened(why.clone()));
            }
            if has_new {
                return Step::Shift {
                    from: self.new_home(),
                    to: Spot::Going,
                };
            }
            let back = displace.back(found, there);
            return back.unwrap_or_else(|| Step::End(Ending::Failed(why.clone())));
        }
        if let Some(step) = displace.next(found, there) {
            return step;
        }
        match found.loaded {
            Loaded::Open(_) => Step::End(Ending::Done),
            Loaded::Gone if !found.past.has(Did::Open) => {
                if found.past.has(Did::Equip) || matches!(found.place, Place::World { .. }) {
                    Self::open(plan)
                } else {
                    Step::Equip {
                        identity: plan.entry.identity,
                        from: Some(displace.spot()),
                        files: self.resets.kept(),
                        to: self.new_home(),
                    }
                }
            }
            Loaded::Gone | Loaded::Opening => Step::Wait(Until::Open),
        }
    }

    fn end(&self, ending: &Ending, view: &mut View) {
        let Some(plan) = &self.plan else { return };
        match ending {
            // What has changed since the world came stays, unless an earlier run has died before.
            Ending::Done => plan.displace.end(view),
            Ending::Unopened(why) => {
                view.put(plan.entry.clone());
                plan.displace.end(view);
                cannot_open(view, self.key(), why);
            }
            Ending::Failed(_) => {
                if view.get(self.key()).is_some() {
                    view.put(plan.displace.kept.entry.clone());
                }
            }
        }
    }

    fn write(&self, into: &mut Fields) {
        let Some(plan) = &self.plan else { return };
        plan.displace.write(into);
        into.put_entry("world", &plan.entry);
        self.resets.write(into);
        if let Some(spawn) = &plan.spawn {
            spawn.write(into);
        }
    }

    fn done(&self) -> Message {
        let number = self.keeps().map_or(0, |kept| kept.number);
        let back = Message::typed(format!("/worlds restore #{number}"));
        Message::new("work.regen.done")
            .arg(self.unload.name())
            .arg(back)
    }

    fn failed(&self, why: Message) -> Message {
        Message::new("work.regen.failed")
            .arg(self.unload.name())
            .arg(why)
    }
}

impl Resets {
    /// The files the new world gets from the old one.
    fn kept(self) -> Vec<&'static str> {
        let all = [(RULES, self.rules), (BORDER, self.border)];
        let kept = all.into_iter().filter(|(_, is_reset)| !is_reset);
        kept.map(|(file, _)| file).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::People;
    use super::super::cut_tests::{Case, key};
    use super::*;

    pub fn cases() -> Vec<Case> {
        vec![
            Case {
                name: "regenerate",
                operation: || {
                    let unload = Unload::new(key("lobby"), "lobby", People::Leave);
                    Box::new(Regenerate::new(unload, NewSeed::Same, Resets::default()))
                },
            },
            Case {
                name: "regenerate with another seed what is not loaded",
                operation: || {
                    let unload = Unload::new(key("mine"), "mine", People::Leave);
                    let resets = Resets {
                        config: true,
                        rules: true,
                        border: false,
                    };
                    Box::new(Regenerate::new(unload, NewSeed::Of(9), resets))
                },
            },
        ]
    }
}
