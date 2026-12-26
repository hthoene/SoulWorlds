//! `anchors.yml` and `links.yml`.

use soulkit::files::Problem;
use soulkit::foreign::Value;
use soulkit::message::Message;

use super::old::{Old, own};
use crate::anchor::{self, Anchor};
use crate::destination::{Reader, Wanted};
use crate::link::{Link, Portal};
use crate::view::View;

impl Old {
    /// The anchors, each as `world:x,y,z:pitch:yaw`. Answers how many are new.
    pub(super) fn fill_anchors(&self, view: &mut View, lost: &mut Vec<Problem>) -> usize {
        let mut new = Vec::new();
        for one in self.anchors.entries() {
            let read = || {
                anchor::check_name(&one.key)?;
                let text = one.value.text().unwrap_or_default();
                let wrong = || Message::new("common.foreign.wrong").arg(one.value.shown());
                // The key of a world can have a colon itself.
                let mut parts = text.rsplitn(4, ':');
                let (yaw, pitch, at) = (parts.next(), parts.next(), parts.next());
                let (world, at) = parts.next().zip(at).ok_or_else(wrong)?;
                let world = self.named(world, view)?;
                let [pitch, yaw] = [pitch, yaw].map(Option::unwrap_or_default);
                let text = format!("{world}:{at},{pitch},{yaw}");
                let reader = Reader {
                    view,
                    loaded: &|_| None,
                };
                let place = Wanted::read(&text, &reader)?.place(None)?;
                Ok(Anchor::new(&one.key, place, view))
            };
            let what = match read() {
                Err(why) => why,
                Ok(anchor) => match view.anchors.find(&one.key) {
                    None => {
                        new.push(anchor);
                        continue;
                    }
                    Some(there) if there.place == anchor.place => continue,
                    Some(_) => own().arg(one.value.shown()),
                },
            };
            lost.push(self.anchors.problem(&one.key, one.line, what));
        }
        let count = new.len();
        for anchor in new {
            view.anchors.set(anchor);
        }
        count
    }

    /// What we call a world of its files, if it is here.
    pub(super) fn named(&self, name: &str, view: &View) -> Result<Box<str>, Message> {
        let world = self.key(name).and_then(|key| view.get(&key));
        let world = world.map(|world| world.entry.name.clone());
        world.ok_or_else(|| Message::new("moving.import.no-world").arg(name))
    }

    /// The links of each world, `kind of portal: to` each. Answers how many are new.
    pub(super) fn fill_links(&self, view: &mut View, lost: &mut Vec<Problem>) -> usize {
        let mut count = 0;
        for world in self
            .links
            .entries()
            .iter()
            .filter(|one| one.key != "version")
        {
            if !matches!(world.value, Value::Map(_)) {
                let what = Message::new("common.foreign.wrong").arg(world.value.shown());
                lost.push(self.links.problem(&world.key, world.line, what));
            }
            let part = self.links.part(&world.key);
            for one in part.entries() {
                let portal = Portal::ALL.iter().find(|(_, word)| *word == one.key);
                let linked = portal.map_or_else(
                    || Err(Message::new("common.foreign.unknown")),
                    |(portal, _)| self.link(view, *portal, &world.key, &one.value),
                );
                match linked {
                    Ok(is_new) => count += usize::from(is_new),
                    Err(what) => lost.push(part.problem(&one.key, one.line, what)),
                }
            }
        }
        count
    }

    fn link(
        &self,
        view: &mut View,
        portal: Portal,
        from: &str,
        to: &Value,
    ) -> Result<bool, Message> {
        let name = to.text().unwrap_or_default();
        let to = self.named(name, view)?;
        let no_world = || Message::new("moving.import.no-world").arg(from);
        let key = self.key(from).ok_or_else(no_world)?;
        let identity = view.get(&key).ok_or_else(no_world)?.entry.identity;
        let there = view.links.find(key.short()).cloned();
        let mut link = there.unwrap_or_else(|| Link::new(key, identity));
        match link.to(portal) {
            Some(there) if there.eq_ignore_ascii_case(&to) => return Ok(false),
            Some(_) => return Err(own().arg(name)),
            None => {}
        }
        link.set(portal, Some(&to));
        view.links.set(link);
        Ok(true)
    }
}
