//! The page with worlds that were deleted, made anew or exchanged and can come back.

use std::sync::Arc;

use soulkit_api::panel::{Block, Choice, Mark, Noun, Press, Shape};
use soulkit_api::{Reason, Refused};
use soulkit_server::Soon;
use soulkit_server::panel::{Ask, Asker, Did, Found, No, Objects, Step, Table};
use soulkit_server::sdk::calls::Data;
use soulworlds_api::Work;
use soulworlds_core::kept::Kept;
use soulworlds_core::view::View;

use super::object::{Object, Sort, Values, asked, shown};
use super::press::{is_on, text, work};
use super::{Ground, may_see};

/// What the page is called, for ever.
pub const PAGE: &str = "deleted";

/// What somebody needs to see them, as with `/worlds deleted`.
const TO_SEE: &str = "soulworlds.core.restore";

/// Nobody changes one here.
pub struct OfKept;

impl Sort for OfKept {
    fn tidy(_: &str, _: &Data) -> Option<Data> {
        None
    }
}

/// The kept worlds, as objects named by their numbers.
pub struct AllKept<G>(Arc<G>);

/// The page, for a panel.
pub fn page<G: Ground>(ground: &Arc<G>) -> Table<AllKept<G>> {
    let kept = Arc::new(AllKept(Arc::clone(ground)));
    let table = Table::new(PAGE, "Deleted worlds", Arc::clone(&kept))
        .info(|info| {
            let help = "Worlds that were deleted, made anew or exchanged. Each is kept for a while, as \
                        the settings below deleted-worlds say, and can come back until then.";
            info.help = Some(help.to_owned());
        })
        .object(|| 0, blocks)
        .noun(Noun::new("deleted world", "deleted worlds"), "No deleted world is kept.")
        .columns(["name", "reason", "since", "until", "size"])
        .searched(["name"])
        .filters(["reason", "name"]);
    ["restore", "exchange", "purge"]
        .into_iter()
        .fold(table, |table, id| {
            let kept = Arc::clone(&kept);
            table.does(id, move |press, who| kept.press(id, press, who))
        })
}

fn blocks() -> Vec<Block> {
    let reasons = [
        ("deleted", "Deleted"),
        ("regenerated", "Made anew"),
        ("exchanged", "Exchanged"),
    ];
    let reasons = Shape::word(reasons.map(|(word, title)| Choice::new(word).title(title)));
    vec![
        Block::section(
            "about",
            "World",
            [
                shown("name", "Name", Shape::text(1, None)),
                shown("number", "Number", Shape::whole(0, i64::MAX)),
                shown("reason", "Why it is kept", reasons),
                shown("since", "Since", Shape::text(1, None)).help("By UTC."),
                shown("until", "Until", Shape::text(1, None))
                    .help("By UTC. Then it is deleted for good. It can be earlier if there are too many.")
                    .optional(),
                shown("size", "Size", Shape::whole(0, i64::MAX)).unit("MB"),
            ],
        ),
        Block::section(
            "works",
            "What can be done",
            [
                Block::button("restore", "Bring back")
                    .mark(Mark::Careful)
                    .help("The world is there again, with everything that belongs to it.")
                    .with(
                        "blocks",
                        vec![
                            asked("restore-as", "Another name", Shape::text(1, Some(100)))
                                .help("Needed if there is a world with its name by now.")
                                .optional(),
                        ],
                    ),
                Block::button("exchange", "Put in the place of the present one")
                    .mark(Mark::Careful)
                    .help("The world that has its name now is kept instead.")
                    .with(
                        "blocks",
                        vec![
                            asked("exchange-away", "Send players away first", Shape::yes_no())
                                .default(false)
                                .help("Players who are there go to the main world."),
                        ],
                    ),
                Block::button("purge", "Delete for good")
                    .mark(Mark::Careful)
                    .help("Nothing brings it back after that."),
            ],
        ),
    ]
}

/// A moment by UTC, `2026-12-24 18:30`.
fn moment(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Howard Hinnant's way from days to a date, with years that begin in March.
    let days = days + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

fn read(view: &View, kept: &Kept) -> Values {
    let whole = |number: u64| Data::Int(i64::try_from(number).unwrap_or(i64::MAX));
    let until = kept.until(&view.settings.deleted_worlds);
    let all = [
        ("name", Some((&*kept.entry.name).into())),
        ("number", Some(whole(kept.number))),
        ("reason", Some(kept.reason.word().into())),
        ("since", Some(moment(kept.since).into())),
        ("until", until.map(|until| moment(until).into())),
        ("size", Some(whole(kept.bytes / 1_000_000))),
    ];
    let all = all.into_iter();
    all.filter_map(|(path, value)| Some((path.to_owned(), value?)))
        .collect()
}

fn find<'v>(view: &'v View, name: &str) -> Option<&'v Kept> {
    let kept = view.kept.find(name.parse().ok()?)?;
    (kept.number.to_string() == name).then_some(&**kept)
}

impl<G: Ground> AllKept<G> {
    fn press(&self, id: &str, press: &Press, who: &Asker) -> Result<Did, No> {
        let name = press.object.as_deref().unwrap_or_default();
        let number = find(&self.0.view(), name).map(|kept| kept.number);
        let number = number.ok_or_else(|| Refused::not_found(&format!("deleted world {name}")))?;
        let wanted = match id {
            "purge" => Work::purge(number),
            "exchange" => {
                let mut restore = Work::restore(number);
                restore.exchange = true;
                restore.send_away = is_on(press, "exchange-away");
                restore
            }
            _ => {
                let mut restore = Work::restore(number);
                restore.to = text(press, "restore-as");
                restore
            }
        };
        work(&*self.0, press, who, &wanted)
    }
}

impl<G: Ground> Objects for AllKept<G> {
    type Object = Object<OfKept>;

    fn list(&self, ask: &Ask) -> Found<Self::Object> {
        let view = self.0.view();
        // The newest is most likely the one.
        let all = view.kept.all().iter().rev();
        let all = all.map(|kept| (kept.number.to_string(), Object::new(read(&view, kept))));
        ask.find(all)
    }

    fn get(&self, name: &str) -> Option<Self::Object> {
        let view = self.0.view();
        let kept = find(&view, name)?;
        Some(Object::new(read(&view, kept)))
    }

    fn apply(&self, step: &mut Step<Self::Object>) -> Result<(), No> {
        step.compare(|name| self.get(name))?;
        if step.take().is_empty() {
            return Ok(());
        }
        let text = "a deleted world cannot be changed: bring it back first";
        Err(Refused::new(Reason::NotAllowed, text).into())
    }

    fn saving(&self) -> Option<&Soon> {
        None
    }

    fn may_see(&self, who: &Asker) -> bool {
        may_see(&*self.0, who, TO_SEE)
    }

    fn title(&self, name: &str, _: &Self::Object) -> Option<String> {
        let view = self.0.view();
        let kept = find(&view, name)?;
        Some(format!("{} (#{name})", kept.entry.name))
    }
}

#[cfg(test)]
mod tests {
    use super::moment;

    #[test]
    fn a_moment_is_a_date_by_utc() {
        assert_eq!(moment(0), "1970-01-01 00:00");
        assert_eq!(moment(951_782_399), "2000-02-28 23:59");
        assert_eq!(moment(951_782_400), "2000-02-29 00:00");
        assert_eq!(moment(1_798_137_000), "2026-12-24 18:30");
    }
}
