//! The folder `deleted/`: what is written there, what is found at the start, and folders nobody needs
//! any more.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use soulkit::files::Problem;
use soulkit::folders::{self, Found, Work};
use soulkit::message::Message;

use super::place::{Place, failed};
use super::spot::Spot;
use super::{Around, Operation};
use crate::kept::{AllKept, Kept};
use crate::world::Environment;

/// What is known about a kept world. In one piece it would look like the key of a text.
pub(super) const RECORD: &str = concat!("kept", ".toml");
/// The number given last. It only grows, so an old click in the chat never means another world.
const LAST: &str = "last";

impl Around<'_> {
    fn record(&self, number: u64) -> PathBuf {
        self.places.spot(&Spot::Record(number)).join(RECORD)
    }

    /// The numbers of all folders in `deleted/`.
    fn numbers(&self) -> io::Result<Vec<u64>> {
        let names = match self.disk.names(&self.places.deleted()) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            names => names?,
        };
        let mut numbers = Vec::new();
        for name in names {
            let name = name?;
            // `05` and `+5` are not ours.
            let number = name.to_str().and_then(|name| name.parse::<u64>().ok());
            numbers.extend(number.filter(|number| *number.to_string() == *name));
        }
        numbers.sort_unstable();
        Ok(numbers)
    }

    /// A number no kept world has ever had. Only one operation at a time asks for one.
    pub(super) fn next_number(&self) -> Result<u64, Message> {
        let folder = self.places.deleted();
        let numbers = self.numbers().map_err(failed(&folder))?;
        let file = folder.join(LAST);
        let last = match self.disk.read(&file) {
            Err(error) if error.kind() == ErrorKind::NotFound => 0,
            Err(error) => return Err(failed(&file)(error)),
            // What is no number was not written here.
            Ok(text) => str::from_utf8(&text)
                .ok()
                .and_then(|text| text.trim().parse().ok())
                .unwrap_or(0),
        };
        Ok(last.max(numbers.last().copied().unwrap_or(0)) + 1)
    }

    /// Writes what is known about a world that is about to be kept. When this answers, it is on the
    /// disk.
    pub(super) fn keep(&self, kept: &Kept) -> io::Result<()> {
        let last = self.places.deleted().join(LAST);
        folders::write(self.disk, &last, kept.number.to_string().as_bytes())?;
        folders::write(
            self.disk,
            &self.record(kept.number),
            kept.to_text().as_bytes(),
        )
    }

    /// Takes that away once the world has left, or has not come. It never takes a world away.
    pub(super) fn forget(&self, number: u64) -> io::Result<()> {
        if self
            .disk
            .look(&self.places.spot(&Spot::Kept(number)))?
            .is_some()
        {
            return Err(io::Error::other("the world is still there"));
        }
        let missing = |done: io::Result<()>| match done {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            done => done,
        };
        missing(self.disk.remove_file(&self.record(number)))?;
        let folder = self.places.spot(&Spot::Record(number));
        // Somebody may have put something else there.
        let is_gone = missing(self.disk.remove_folder(&folder)).is_ok();
        if is_gone {
            missing(self.disk.flush(&self.places.deleted()))?;
        }
        Ok(())
    }

    /// All kept worlds, at the start. What was left behind without a world goes, unless one of these
    /// operations still needs it. Touches files.
    pub fn kept(&self, unfinished: &[(u64, Box<dyn Operation>)]) -> (AllKept, Vec<Problem>) {
        let folder = self.places.deleted();
        let mut problems = Vec::new();
        let numbers = self.numbers().unwrap_or_else(|error| {
            problems.push(Problem::failed(folder.display().to_string(), &error));
            Vec::new()
        });
        let spots: Vec<_> = unfinished.iter().flat_map(|(_, one)| one.spots()).collect();
        let mut all = Vec::new();
        for number in numbers {
            let world = self.places.spot(&Spot::Kept(number));
            if matches!(self.disk.look(&world), Ok(None)) {
                if !spots.contains(&Spot::Kept(number)) {
                    // Only a file that says nothing any more.
                    let _ = self.forget(number);
                }
                continue;
            }
            let path = self.record(number);
            let read = self.disk.read(&path).ok();
            let text = read.and_then(|text| String::from_utf8(text).ok());
            let kept = text.and_then(|text| Kept::from_text(&text).ok());
            if let Some(kept) = kept.filter(|kept| kept.number == number) {
                all.push(kept);
                continue;
            }
            let why = Message::new("work.kept.damaged").arg(number);
            problems.push(Problem::of(path.display().to_string(), why));
            all.extend(self.unknown(number, &world));
        }
        (AllKept::new(all), problems)
    }

    /// What the folder itself tells about a kept world.
    fn unknown(&self, number: u64, world: &Path) -> Option<Kept> {
        let kinds = self.kinds(world).unwrap_or_default();
        let environment = kinds.first().copied().unwrap_or(Environment::Normal);
        let identity = match self.look_at(world) {
            Ok(Place::World { identity, .. }) => identity,
            _ => None,
        };
        Kept::damaged(number, environment, identity)
    }

    /// The next folder nobody needs any more, as work that deletes it piece by piece. What cannot be
    /// deleted now comes again at the next start: `tried` are the paths that are passed over.
    pub fn going(&self, tried: &[PathBuf]) -> Option<(PathBuf, Work)> {
        let work = self.places.work();
        let names = self.disk.names(&work).ok()?;
        let start = self.places.spot(&Spot::Going);
        let start = start.file_name()?.to_str()?.to_owned();
        let going = names.filter_map(Result::ok).find_map(|name| {
            let path = work.join(&name);
            let is_going = name.to_str()?.starts_with(&start) && !tried.contains(&path);
            let is_there = matches!(self.disk.look(&path), Ok(Some(Found::Folder { .. })));
            (is_going && is_there).then_some(path)
        })?;
        Some((going.clone(), Work::delete(&going)))
    }
}
