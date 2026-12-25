//! The worlds in force. Whoever changes them does it here, so that handlers and files follow.

use std::fmt;
use std::io;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::state::Follow as _;
use soulkit_server::sdk::info;
use soulkit_server::texts::Markup;
use soulkit_server::{Soon, Texts, Wait, Wake, who};
use soulworlds_core::name::Key;
use soulworlds_core::store::{Configured, FILE, Files, Known, Renewed};
use soulworlds_core::view::{Need, Status, View};

use crate::needs::Handlers;
use crate::players::notice;

/// A command that changes much is written once, and nothing is missing for long.
const WAIT: Wait = Wait {
    quiet: Duration::from_millis(500),
    most: Duration::from_secs(1),
};

/// The worlds, for everybody who asks or changes. Clones share them.
#[derive(Clone, Debug)]
pub struct Worlds {
    known: Arc<Known<Handlers>>,
    saving: Soon,
    /// They take their colours and the name from the settings. The commands bring them, which need
    /// the worlds themselves.
    texts: Arc<OnceLock<Arc<Texts>>>,
    waiting: Arc<Waiting>,
    followers: Arc<RwLock<Vec<Follower>>>,
}

/// Looks at the worlds after each change, on the thread that has made it.
struct Follower(Box<dyn Fn(&View) + Send + Sync>);

impl fmt::Debug for Follower {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Follower").finish_non_exhaustive()
    }
}

/// Who waits until it is decided whether a world opens.
#[derive(Default)]
struct Waiting(Mutex<Vec<(Key, Settled)>>);

/// Told whether it is open now.
type Settled = Box<dyn FnOnce(bool) + Send>;

impl fmt::Debug for Waiting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Waiting").finish_non_exhaustive()
    }
}

impl Worlds {
    /// Reads the files and puts the handlers to rest that nobody needs.
    pub fn open(folder: PathBuf, wake: Wake<Need>) -> (Self, Vec<Problem>) {
        let (known, problems) = Known::open(folder, Handlers(wake));
        known.follow().after(&known.view());
        let known = Arc::new(known);
        let file = Arc::clone(&known);
        let saving = Soon::new(FILE, WAIT, move || {
            // The console has said so, and a repaired file is written after it has been read.
            if file.read().is_closed {
                return file.save_names();
            }
            file.save()?;
            if file.read().settings.misc.global_debug > 2 {
                info!("{FILE} is written");
            }
            Ok(())
        });
        let worlds = Self {
            known,
            saving,
            texts: Arc::default(),
            waiting: Arc::default(),
            followers: Arc::default(),
        };
        (worlds, problems)
    }

    /// The worlds for one question, to be let go soon.
    #[inline]
    pub fn read(&self) -> impl Deref<Target = Arc<View>> + use<> {
        self.known.read()
    }

    /// The worlds to keep.
    pub fn view(&self) -> Arc<View> {
        self.known.view()
    }

    /// Changes the worlds, from any thread. `edit` gets the newest ones and must neither call the
    /// server nor change them another time. The file follows within a second.
    pub fn change<R>(&self, edit: impl FnOnce(&mut View) -> R) -> R {
        self.change_for(None, edit)
    }

    /// The same for somebody, whom the log names if it is told of changes.
    pub fn change_for<R>(&self, by: Option<Sender>, edit: impl FnOnce(&mut View) -> R) -> R {
        let level = self.read().settings.misc.global_debug;
        let before = (level > 0).then(|| self.view());
        let result = self.known.change(edit);
        if let Some(before) = before {
            self.tell_changes(&before, by, level);
        }
        self.saving.ask();
        self.settle();
        result
    }

    /// Goes on as soon as a world is not opening any more, perhaps at once: from any thread, with
    /// whether it is open.
    pub fn when_settled(&self, world: Key, then: impl FnOnce(bool) + Send + 'static) {
        let waiting = self.waiting.0.lock();
        let mut waiting = waiting.unwrap_or_else(PoisonError::into_inner);
        waiting.push((world, Box::new(then)));
        drop(waiting);
        self.settle();
    }

    /// Lets this look at the worlds after each change. It holds nothing that holds the worlds.
    /// Only while the plugin loads.
    pub fn follow(&self, look: impl Fn(&View) + Send + Sync + 'static) {
        let followers = self.followers.write();
        let mut followers = followers.unwrap_or_else(PoisonError::into_inner);
        followers.push(Follower(Box::new(look)));
    }

    /// Tells everybody who follows what becomes of worlds.
    fn settle(&self) {
        let followers = self.followers.read();
        for Follower(look) in followers.unwrap_or_else(PoisonError::into_inner).iter() {
            look(&self.view());
        }
        let status = |view: &View, key: &Key| view.get(key).map(|world| world.status.clone());
        let mut waiting = self
            .waiting
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if waiting.is_empty() {
            return;
        }
        let view = self.view();
        let is_settled = |(key, _): &mut (Key, Settled)| !view.is_coming(key);
        let settled: Vec<_> = waiting.extract_if(.., is_settled).collect();
        drop(waiting);
        for (key, then) in settled {
            then(matches!(status(&view, &key), Some(Status::Open(_))));
        }
    }

    /// Writes for an operator who looks for a mistake what a change has done, and perhaps what others
    /// have changed at the same moment.
    fn tell_changes(&self, before: &View, by: Option<Sender>, level: u32) {
        let by = match by {
            Some(Sender::Player(id)) => who::name(id).map(|name| format!(" by {name}")),
            Some(Sender::Console) => Some(" by the console".to_owned()),
            _ => None,
        };
        let by = by.unwrap_or_default();
        let now = self.view();
        for world in now.worlds() {
            let old = before.get(&world.entry.key);
            let is_same = old.is_some_and(|old| {
                Arc::ptr_eq(&old.entry, &world.entry) && old.status == world.status
            });
            if !is_same {
                info!("{} has changed{by}, {:?}", world.entry.key, world.status);
            }
        }
        for world in before.worlds() {
            if now.get(&world.entry.key).is_none() {
                info!("{} is not known any more", world.entry.key);
            }
        }
        if level > 1 {
            info!("handlers awake: {:?}", self.awake());
        }
    }

    /// The topics of the handlers that are awake.
    pub fn awake(&self) -> Vec<String> {
        let awake = self.known.follow().0.awake();
        let mut topics: Vec<_> = awake.map(|need| format!("{need:?}")).collect();
        topics.sort_unstable();
        topics.dedup();
        topics
    }

    /// Writes what has changed. When this returns, it is on the disk. Beside the tick only.
    pub fn save(&self) -> io::Result<()> {
        self.known.save()
    }

    /// Writes what is left, for the end of the plugin.
    pub fn finish(&self) {
        self.saving.finish();
    }

    /// These texts look as the settings say from now on.
    pub fn speak_with(&self, texts: &Arc<Texts>) {
        let texts = self.texts.get_or_init(|| Arc::clone(texts));
        let settings = &self.view().settings;
        // Operators write colours as they do in aliases.
        texts.read_markup_as(Markup::Legacy);
        texts.use_palette(settings.colors.palette());
        texts.use_name(&settings.messages.prefix);
    }

    /// Tells somebody something; what is for no player goes to the log.
    pub fn tell(&self, to: Sender, what: Message) {
        if let Some(texts) = self.texts.get() {
            texts.send(to, vec![what]);
        }
    }

    /// Writes problems to the log.
    pub fn log(&self, problems: &[Problem]) {
        if let Some(texts) = self.texts.get() {
            texts.log(problems);
        }
    }

    /// The texts, once the commands have brought them.
    pub fn texts(&self) -> Option<&Arc<Texts>> {
        self.texts.get()
    }

    fn look_again(&self) {
        if let Some(texts) = self.texts.get() {
            self.speak_with(texts);
        }
    }
}

impl Files for Worlds {
    fn reload(&self) -> Renewed {
        let renewed = self.known.reload();
        self.look_again();
        // What could not be written into a file that was damaged until now.
        self.saving.ask();
        // Worlds somebody waits for may have gone from the file.
        self.settle();
        notice::conflicts(self);
        renewed
    }

    fn configure(&self, key: &str, typed: &str) -> Result<Configured, Vec<Problem>> {
        let set = self.known.configure(key, typed);
        self.look_again();
        self.settle();
        set
    }
}
