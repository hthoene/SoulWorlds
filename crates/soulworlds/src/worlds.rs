//! The worlds in force. Whoever changes them does it here, so that handlers and files follow.

use std::fmt;
use std::io;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use soulkit::command::Sender;
use soulkit::config::Current;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit::state::Follow as _;
use soulkit_server::api::Tell;
use soulkit_server::register::Source;
use soulkit_server::sdk::{Ctx, info};
use soulkit_server::texts::Markup;
use soulkit_server::{Soon, Texts, Wait, Wake, who};
use soulworlds_api::{SAVED, Saved};
use soulworlds_commands::{Answers, Asker};
use soulworlds_core::settings::Settings;
use soulworlds_core::store::{Configured, FILE, Files, Known, Renewed, Written};
use soulworlds_core::view::{Need, View};

use crate::needs::Handlers;
use crate::offer::Others;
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
    /// Tells that the file of the worlds was written, or could not be.
    saved: Tell<Saved>,
    /// They take their colours and the name from the settings. The commands bring them, which need
    /// the worlds themselves.
    texts: Arc<OnceLock<Arc<Texts>>>,
    followers: Arc<RwLock<Vec<Follower>>>,
    /// The plugins that ask and hear what becomes of them.
    others: Others,
}

/// A command somebody has typed, for answers that come later.
#[derive(Debug)]
pub struct Typed {
    pub source: Source,
    pub worlds: Worlds,
}

impl Answers for Typed {
    fn answer(&self, what: Message) {
        if let Some(texts) = self.worlds.texts() {
            self.source.reply(texts).send(vec![what]);
        }
    }
}

/// Looks at the worlds after each change, on the thread that has made it.
struct Follower(Box<dyn Fn(&View) + Send + Sync>);

impl fmt::Debug for Follower {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Follower").finish_non_exhaustive()
    }
}

/// Writes what has changed, and tells others of it.
fn save(known: &Known<Handlers>, saved: &Tell<Saved>) -> io::Result<()> {
    let before = known.written();
    let done = known.save();
    let now = known.written();
    let is_same = |(old, new)| Arc::ptr_eq(old, new);
    let is_same = before.problem == now.problem
        && before.entries.len() == now.entries.len()
        && before.entries.iter().zip(&now.entries).all(is_same);
    if !is_same {
        saved.add(Saved::new(now.problem));
    }
    done
}

impl Worlds {
    /// Reads the files and puts the handlers to rest that nobody needs.
    pub fn open(folder: PathBuf, wake: Wake<Need>, others: Others) -> (Self, Vec<Problem>) {
        let (known, problems) = Known::open(folder, Handlers(wake));
        known.follow().after(&known.view());
        let known = Arc::new(known);
        let file = Arc::clone(&known);
        let saved = Tell::new(SAVED);
        let telling = saved.clone();
        let saving = Soon::new(FILE, WAIT, move || {
            // The console has said so, and a repaired file is written after it has been read.
            if file.read().is_closed {
                return file.save_names();
            }
            save(&file, &telling)?;
            if file.read().settings.misc.global_debug > 2 {
                info!("{FILE} is written");
            }
            Ok(())
        });
        let worlds = Self {
            known,
            saving,
            saved,
            texts: Arc::default(),
            followers: Arc::default(),
            others,
        };
        (worlds, problems)
    }

    /// The plugins that ask and hear what becomes of them.
    pub const fn others(&self) -> &Others {
        &self.others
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
        let is_told = self.others.hear_properties();
        // Under the lock, so that two changes at the same moment are not told twice.
        let mut changed = None;
        let result = self.known.change(|view| {
            let old = is_told.then(|| view.clone());
            let result = edit(view);
            changed = old.map(|old| (old, view.clone()));
            result
        });
        if let Some((old, new)) = changed {
            self.others.tell_changes(&old, &new, by);
        }
        if let Some(before) = before {
            self.tell_changes(&before, by, level);
        }
        self.saving.ask();
        self.tell_followers();
        result
    }

    /// Lets this look at the worlds after each change. It holds nothing that holds the worlds.
    /// Only while the plugin loads.
    pub fn follow(&self, look: impl Fn(&View) + Send + Sync + 'static) {
        let followers = self.followers.write();
        let mut followers = followers.unwrap_or_else(PoisonError::into_inner);
        followers.push(Follower(Box::new(look)));
    }

    /// Tells everybody who follows what becomes of worlds.
    fn tell_followers(&self) {
        let followers = self.followers.read();
        for Follower(look) in followers.unwrap_or_else(PoisonError::into_inner).iter() {
            look(&self.view());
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
        save(&self.known, &self.saved)
    }

    /// What writes the files after a change.
    pub const fn saving(&self) -> &Soon {
        &self.saving
    }

    /// The settings with their file, for a page that shows them.
    pub fn settings(&self) -> &Arc<Current<Settings>> {
        self.known.settings()
    }

    /// Keeps the settings' file as it is among its last versions, and says why it cannot.
    pub fn keep_settings(&self) -> Vec<Problem> {
        self.known.keep_settings().err().unwrap_or_default()
    }

    /// Settings somebody has changed on a page count from now on.
    pub fn use_settings(&self) {
        self.known.use_settings();
        self.look_again();
        self.tell_followers();
    }

    /// The worlds as their file has them. Waits for no file.
    pub fn written(&self) -> Written {
        self.known.written()
    }

    /// Writes what is left, for the end of the plugin.
    pub fn finish(&self, ctx: &Ctx<'_>) {
        self.saving.finish();
        self.saved.finish(ctx);
    }

    /// These texts look as the settings say from now on.
    pub fn speak_with(&self, texts: &Arc<Texts>) {
        let texts = self.texts.get_or_init(|| Arc::clone(texts));
        let settings = &self.view().settings;
        // Operators write colours as they do in aliases.
        texts.read_markup_as(Markup::Legacy);
        texts.use_palette(settings.colors.palette());
        texts.use_name(&settings.messages.prefix);
        texts.use_default_language(&settings.messages.default_language);
    }

    /// Tells somebody something; what is for no player goes to the log.
    pub fn tell(&self, to: impl Into<Asker>, what: Message) {
        let to = to.into();
        if let Some(line) = to.line {
            line.answer(what);
        } else if let Some(texts) = self.texts.get() {
            texts.send(to.sender, vec![what]);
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
        let before = self.others.hear_properties().then(|| self.view());
        let renewed = self.known.reload();
        if let Some(before) = before {
            self.others.tell_changes(&before, &self.view(), None);
        }
        self.look_again();
        // What could not be written into a file that was damaged until now.
        self.saving.ask();
        // Worlds somebody waits for may have gone from the file.
        self.tell_followers();
        notice::conflicts(self);
        renewed
    }

    fn stored(&self) -> Arc<Settings> {
        self.known.stored()
    }

    fn configure(&self, key: &str, typed: &str) -> Result<Configured, Vec<Problem>> {
        let set = self.known.configure(key, typed);
        self.look_again();
        self.tell_followers();
        set
    }
    fn settle(
        &self,
        edit: &mut dyn FnMut(&Settings) -> Settings,
    ) -> Result<Vec<String>, Vec<Problem>> {
        let set = self.known.settle(edit);
        self.look_again();
        self.tell_followers();
        set
    }
}
