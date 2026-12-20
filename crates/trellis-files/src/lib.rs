//! The system's file dialogs, opened without blocking the window, one way for every program
//! built on Trellis to open its pickers.
//!
//! A synchronous `rfd::FileDialog` runs inside the frame, while winit still
//! holds its event handler: on macOS the panel's own run loop (`runModal`)
//! then hands winit events it cannot take, and moving or resizing the panel
//! aborts the app. So every dialog of the window is an `rfd::AsyncFileDialog`
//! started here: macOS shows it as a sheet on the window, Windows and Linux
//! on a thread of rfd's, and its future is polled with a waker that repaints
//! the window. What it answers waits under the caller's [`egui::Id`] until
//! the caller takes it in a later frame ([`path`], [`paths`], [`take`]).
//!
//! One dialog is open at a time: a second Browse while one is up does
//! nothing. An answer nobody takes within `KEPT_FRAMES` frames (the page
//! that asked was left) is dropped, as is one still waiting when the next
//! dialog opens. A program calls [`poll`] at the start of every frame. A program may well
//! reject `rfd::FileDialog` in its own checks everywhere but a picker shown before the window
//! opens.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll, Wake, Waker};

/// Frames an answer waits for its caller after the one it came in.
const KEPT_FRAMES: u64 = 2;

/// What a dialog asks the user for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// One existing file.
    File,
    /// Existing files.
    Files,
    /// One folder.
    Folder,
    /// Folders.
    Folders,
    /// One file, or a folder where none is chosen.
    FileOrFolder,
    /// Where to write a new file.
    Save,
}

/// A file dialog to open: what it picks and how it is set up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    /// What it picks.
    pick: Pick,
    /// The panel's title.
    title: Option<String>,
    /// The folder it starts in.
    directory: Option<PathBuf>,
    /// The name a save dialog proposes.
    file_name: Option<String>,
    /// The kinds of file shown: a name and its suffixes.
    filters: Vec<(String, Vec<String>)>,
}

impl Dialog {
    /// A dialog picking `pick`, otherwise as the system sets it up.
    fn new(pick: Pick) -> Self {
        Self { pick, title: None, directory: None, file_name: None, filters: Vec::new() }
    }

    /// Pick one existing file.
    pub fn file() -> Self {
        Self::new(Pick::File)
    }

    /// Pick existing files.
    pub fn files() -> Self {
        Self::new(Pick::Files)
    }

    /// Pick one folder.
    pub fn folder() -> Self {
        Self::new(Pick::Folder)
    }

    /// Pick folders.
    pub fn folders() -> Self {
        Self::new(Pick::Folders)
    }

    /// Pick a file or a folder: one panel taking both on macOS; elsewhere a
    /// file panel, then, cancelled, a folder panel.
    pub fn file_or_folder() -> Self {
        Self::new(Pick::FileOrFolder)
    }

    /// Choose where to save a new file.
    pub fn save() -> Self {
        Self::new(Pick::Save)
    }

    /// The panel's title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The folder the panel starts in.
    pub fn directory(mut self, directory: impl Into<PathBuf>) -> Self {
        self.directory = Some(directory.into());
        self
    }

    /// The name a save panel proposes.
    pub fn file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = Some(name.into());
        self
    }

    /// Show the files named `name` ending in one of `suffixes` (no dot).
    pub fn filter(mut self, name: impl Into<String>, suffixes: &[&str]) -> Self {
        self.filters.push((name.into(), suffixes.iter().map(ToString::to_string).collect()));
        self
    }

    /// rfd's dialog set up as this one.
    fn builder(&self) -> rfd::AsyncFileDialog {
        let mut dialog = rfd::AsyncFileDialog::new();
        if let Some(title) = &self.title {
            dialog = dialog.set_title(title);
        }
        if let Some(directory) = &self.directory {
            dialog = dialog.set_directory(directory);
        }
        if let Some(name) = &self.file_name {
            dialog = dialog.set_file_name(name);
        }
        for (name, suffixes) in &self.filters {
            dialog = dialog.add_filter(name, suffixes);
        }
        dialog
    }

    /// The future of the system's panel. On macOS building it shows the
    /// sheet; on Windows and Linux the first poll does.
    fn show(self) -> Answer {
        /// One handle as a path.
        fn one(handle: Option<rfd::FileHandle>) -> Chosen {
            handle.map_or(Chosen::Cancelled, |handle| Chosen::One(handle.path().to_path_buf()))
        }
        /// Handles as paths.
        fn many(handles: Option<Vec<rfd::FileHandle>>) -> Chosen {
            match handles {
                Some(handles) if !handles.is_empty() => {
                    Chosen::Many(handles.iter().map(|handle| handle.path().to_path_buf()).collect())
                }
                _ => Chosen::Cancelled,
            }
        }
        let dialog = self.builder();
        match self.pick {
            Pick::File => {
                let future = dialog.pick_file();
                Box::pin(async move { one(future.await) })
            }
            Pick::Files => {
                let future = dialog.pick_files();
                Box::pin(async move { many(future.await) })
            }
            Pick::Folder => {
                let future = dialog.pick_folder();
                Box::pin(async move { one(future.await) })
            }
            Pick::Folders => {
                let future = dialog.pick_folders();
                Box::pin(async move { many(future.await) })
            }
            #[cfg(target_os = "macos")]
            Pick::FileOrFolder => {
                let future = dialog.pick_file_or_folder();
                Box::pin(async move { one(future.await) })
            }
            #[cfg(not(target_os = "macos"))]
            Pick::FileOrFolder => {
                let file = dialog.pick_file();
                let folder = self.builder();
                // The folder panel is built only once the file panel is
                // cancelled, so the two never show at once.
                Box::pin(async move {
                    match file.await {
                        Some(handle) => one(Some(handle)),
                        None => one(folder.pick_folder().await),
                    }
                })
            }
            Pick::Save => {
                let future = dialog.save_file();
                Box::pin(async move { one(future.await) })
            }
        }
    }
}

/// What a dialog answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// Closed without a choice.
    Cancelled,
    /// The one path chosen.
    One(PathBuf),
    /// The paths chosen in a dialog taking several.
    Many(Vec<PathBuf>),
}

impl Chosen {
    /// The paths chosen, none when cancelled.
    pub fn into_paths(self) -> Vec<PathBuf> {
        match self {
            Self::Cancelled => Vec::new(),
            Self::One(path) => vec![path],
            Self::Many(paths) => paths,
        }
    }
}

/// A dialog's answer still to come.
pub type Answer = Pin<Box<dyn Future<Output = Chosen> + Send>>;

/// The dialog open, and who asked for it.
struct Open {
    /// The caller's key.
    id: egui::Id,
    /// Its answer, polled each frame.
    answer: Answer,
}

/// An answer waiting for its caller.
struct Done {
    /// The caller's key.
    id: egui::Id,
    /// What was chosen.
    chosen: Chosen,
    /// The frame it came in.
    frame: u64,
}

/// The window's dialog: open, or answered and not taken yet.
#[derive(Default)]
struct State {
    /// The dialog open.
    open: Option<Open>,
    /// The last answer, until taken or dropped.
    done: Option<Done>,
}

/// [`State`] as kept in the context's temporary data.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<State>>);

/// The waker of a dialog's answer: a repaint of the window, whose next
/// frame polls it.
struct Repaint(egui::Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.request_repaint();
    }
}

/// The window's dialog state.
fn shared(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Shared>(egui::Id::new("trellis-files")).clone())
}

/// The state locked; a lock poisoned by a panic elsewhere is still the
/// state, which this module never leaves half written.
fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Open `dialog` for the caller `id`. Nothing opens, and `false` is the
/// answer, while another dialog is open.
pub fn open(ctx: &egui::Context, id: impl Into<egui::Id>, dialog: Dialog) -> bool {
    start(ctx, id.into(), move || dialog.show())
}

/// Wait for `answer` as for a dialog's, for the caller `id`: a picker of the program's own,
/// or a test's stand-in for the system's panel. `false`, and `answer` dropped, while another
/// dialog is open.
pub fn open_with(ctx: &egui::Context, id: impl Into<egui::Id>, answer: Answer) -> bool {
    start(ctx, id.into(), move || answer)
}

/// Start the answer `show` makes (which may show a panel at once), for the
/// caller `id`, and poll it once: on Windows and Linux the panel comes up
/// only then. The dialog open is polled first: one that has answered, though
/// no frame has polled it yet, is no longer open and does not refuse this one.
fn start(ctx: &egui::Context, id: egui::Id, show: impl FnOnce() -> Answer) -> bool {
    poll(ctx);
    let shared = shared(ctx);
    {
        let mut state = lock(&shared);
        if state.open.is_some() {
            return false;
        }
        // An answer not taken yet is superseded.
        state.done = None;
    }
    let answer = show();
    lock(&shared).open = Some(Open { id, answer });
    poll(ctx);
    true
}

/// Poll the open dialog, and drop an answer left untaken. The app calls it
/// at the start of every frame, so a dialog whose page was left still ends.
pub fn poll(ctx: &egui::Context) {
    let shared = shared(ctx);
    let frame = ctx.cumulative_frame_nr();
    // Polled outside the lock: a future may wake at once.
    let open = {
        let mut state = lock(&shared);
        if let Some(done) = &state.done {
            if frame > done.frame + KEPT_FRAMES {
                state.done = None;
            } else {
                // The frames that drop it must come.
                ctx.request_repaint();
            }
        }
        state.open.take()
    };
    let Some(mut open) = open else { return };
    let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
    let polled = open.answer.as_mut().poll(&mut Context::from_waker(&waker));
    let mut state = lock(&shared);
    match polled {
        Poll::Ready(chosen) => {
            state.done = Some(Done { id: open.id, chosen, frame });
            ctx.request_repaint();
        }
        Poll::Pending => state.open = Some(open),
    }
}

/// The key of the picker opened by the Browse button beside the field
/// `field` (`trellis_egui::controls::browse_field`).
pub fn beside(field: egui::Id) -> egui::Id {
    field.with("browse")
}

/// What the dialog the caller `id` opened answered, once it has; taken, so
/// given once.
pub fn take(ctx: &egui::Context, id: impl Into<egui::Id>) -> Option<Chosen> {
    let id = id.into();
    poll(ctx);
    let shared = shared(ctx);
    let mut state = lock(&shared);
    if state.done.as_ref().is_some_and(|done| done.id == id) {
        return state.done.take().map(|done| done.chosen);
    }
    None
}

/// The caller's dialog: opened with what `dialog` makes when `clicked`;
/// the one path chosen in it once it answers (`None` until then, and when
/// it was cancelled).
pub fn path(
    ctx: &egui::Context,
    id: impl Into<egui::Id>,
    clicked: bool,
    dialog: impl FnOnce() -> Dialog,
) -> Option<PathBuf> {
    paths(ctx, id, clicked, dialog).and_then(|paths| paths.into_iter().next())
}

/// The caller's dialog: opened with what `dialog` makes when `clicked`;
/// the paths chosen in it once it answers (`None` until then, and when it
/// was cancelled).
pub fn paths(
    ctx: &egui::Context,
    id: impl Into<egui::Id>,
    clicked: bool,
    dialog: impl FnOnce() -> Dialog,
) -> Option<Vec<PathBuf>> {
    let id = id.into();
    if clicked {
        open(ctx, id, dialog());
    }
    Some(take(ctx, id)?.into_paths()).filter(|paths| !paths.is_empty())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A dialog's answer the test gives: polls counted, the waker kept.
    #[derive(Clone, Default)]
    struct Fake {
        /// The answer, once given.
        answer: Arc<Mutex<Option<Chosen>>>,
        /// The waker of the last poll.
        waker: Arc<Mutex<Option<Waker>>>,
        /// Polls so far.
        polls: Arc<AtomicUsize>,
    }

    impl Fake {
        /// The answer as the module polls it.
        fn answer(&self) -> Answer {
            let fake = self.clone();
            Box::pin(std::future::poll_fn(move |cx| {
                fake.polls.fetch_add(1, Ordering::SeqCst);
                match fake.answer.lock().expect("the mutex is never poisoned in this test").take() {
                    Some(chosen) => Poll::Ready(chosen),
                    None => {
                        *fake.waker.lock().expect("the mutex is never poisoned in this test") =
                            Some(cx.waker().clone());
                        Poll::Pending
                    }
                }
            }))
        }

        /// Answer `chosen`, as the system does: the waker woken.
        fn give(&self, chosen: Chosen) {
            *self.answer.lock().expect("the mutex is never poisoned in this test") = Some(chosen);
            if let Some(waker) = self.waker.lock().expect("the mutex is never poisoned in this test").take() {
                waker.wake();
            }
        }

        fn polls(&self) -> usize {
            self.polls.load(Ordering::SeqCst)
        }
    }

    /// Whether a dialog is open.
    fn is_open(ctx: &egui::Context) -> bool {
        lock(&shared(ctx)).open.is_some()
    }

    /// A context counting the repaints asked for.
    fn context() -> (egui::Context, Arc<AtomicUsize>) {
        let ctx = egui::Context::default();
        let repaints = Arc::new(AtomicUsize::new(0));
        let counted = repaints.clone();
        ctx.set_request_repaint_callback(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        (ctx, repaints)
    }

    /// One frame, its passes running `ui`.
    fn frame(ctx: &egui::Context, mut ui: impl FnMut(&mut egui::Ui)) {
        ctx.run_ui(egui::RawInput::default(), |inner| ui(inner)).textures_delta.clear();
    }

    fn id(name: &str) -> egui::Id {
        egui::Id::new(name)
    }

    #[test]
    fn a_started_dialog_is_polled_at_once_and_its_waker_repaints() {
        let (ctx, repaints) = context();
        let fake = Fake::default();
        assert!(start(&ctx, id("a"), || fake.answer()));
        // Windows starts its panel's thread on the first poll.
        assert_eq!(fake.polls(), 1);
        assert!(is_open(&ctx));
        assert_eq!(take(&ctx, id("a")), None);
        let before = repaints.load(Ordering::SeqCst);
        fake.give(Chosen::One("/data/street.zip".into()));
        assert!(repaints.load(Ordering::SeqCst) > before, "the answer wakes the window");
        assert_eq!(take(&ctx, id("a")), Some(Chosen::One("/data/street.zip".into())));
        assert!(!is_open(&ctx));
        assert_eq!(take(&ctx, id("a")), None, "given once");
    }

    #[test]
    fn a_pending_dialog_answers_in_a_later_frame_one_path_many_or_none() {
        let (ctx, _) = context();
        for (chosen, expected) in [
            (Chosen::One("/a".into()), Some(vec![PathBuf::from("/a")])),
            (Chosen::Many(vec!["/a".into(), "/b".into()]), Some(vec![PathBuf::from("/a"), PathBuf::from("/b")])),
            (Chosen::Cancelled, None),
        ] {
            let fake = Fake::default();
            assert!(start(&ctx, id("p"), || fake.answer()));
            let mut seen = Vec::new();
            for _ in 0..3 {
                frame(&ctx, |ui| seen.push(paths(ui.ctx(), id("p"), false, Dialog::files)));
            }
            assert!(seen.iter().all(Option::is_none), "still open: {seen:?}");
            fake.give(chosen.clone());
            frame(&ctx, |ui| {
                poll(ui.ctx());
                seen.push(paths(ui.ctx(), id("p"), false, Dialog::files));
            });
            assert_eq!(seen.last().cloned().flatten(), expected);
            assert!(!is_open(&ctx));
        }
        let fake = Fake::default();
        assert!(start(&ctx, id("one"), || fake.answer()));
        fake.give(Chosen::Many(vec!["/x".into(), "/y".into()]));
        assert_eq!(path(&ctx, id("one"), false, Dialog::file), Some("/x".into()));
    }

    #[test]
    fn one_dialog_at_a_time() {
        let (ctx, _) = context();
        let (first, second) = (Fake::default(), Fake::default());
        assert!(start(&ctx, id("a"), || first.answer()));
        let mut shown = false;
        assert!(!start(&ctx, id("b"), || {
            shown = true;
            second.answer()
        }));
        assert!(!shown, "a second panel is never even built");
        assert_eq!(second.polls(), 0);
        first.give(Chosen::One("/a".into()));
        assert_eq!(take(&ctx, id("b")), None, "not the second caller's");
        assert_eq!(take(&ctx, id("a")), Some(Chosen::One("/a".into())));
        assert!(start(&ctx, id("b"), || second.answer()), "closed, another may open");
    }

    #[test]
    fn an_answer_nobody_takes_is_dropped_after_some_frames_or_by_the_next_dialog() {
        let (ctx, _) = context();
        let fake = Fake::default();
        assert!(start(&ctx, id("left"), || fake.answer()));
        fake.give(Chosen::One("/a".into()));
        for _ in 0..=KEPT_FRAMES + 1 {
            frame(&ctx, |ui| poll(ui.ctx()));
        }
        assert_eq!(take(&ctx, id("left")), None, "the page that asked was left");

        let (first, second) = (Fake::default(), Fake::default());
        assert!(start(&ctx, id("a"), || first.answer()));
        first.give(Chosen::One("/a".into()));
        poll(&ctx);
        assert!(start(&ctx, id("b"), || second.answer()));
        second.give(Chosen::Cancelled);
        assert_eq!(take(&ctx, id("a")), None, "superseded by the next dialog");
        assert_eq!(take(&ctx, id("b")), Some(Chosen::Cancelled));
    }

    #[test]
    fn an_answer_is_kept_for_a_caller_drawn_a_frame_later() {
        let (ctx, _) = context();
        let fake = Fake::default();
        assert!(start(&ctx, id("a"), || fake.answer()));
        fake.give(Chosen::One("/a".into()));
        frame(&ctx, |ui| poll(ui.ctx()));
        let mut taken = None;
        frame(&ctx, |ui| taken = take(ui.ctx(), id("a")));
        assert_eq!(taken, Some(Chosen::One("/a".into())));
    }

    #[test]
    fn dialogs_are_set_up_as_asked() {
        let dialog = Dialog::save().title("t").file_name("a.zip").directory("/d").filter("ZIP", &["zip"]);
        assert_eq!(dialog.pick, Pick::Save);
        assert_eq!(
            (dialog.title.as_deref(), dialog.file_name.as_deref(), dialog.directory),
            (Some("t"), Some("a.zip"), Some(PathBuf::from("/d")))
        );
        assert_eq!(dialog.filters, vec![("ZIP".to_string(), vec!["zip".to_string()])]);
        assert_eq!(Chosen::Cancelled.into_paths(), Vec::<PathBuf>::new());
        assert_eq!(Dialog::file_or_folder().pick, Pick::FileOrFolder);
        assert_eq!(Dialog::folders().pick, Pick::Folders);
    }

    #[test]
    fn a_dialog_of_the_program_s_own_waits_as_the_system_s_does() {
        let (ctx, _) = context();
        let fake = Fake::default();
        assert!(open_with(&ctx, id("own"), fake.answer()));
        assert!(!open_with(&ctx, id("other"), Box::pin(std::future::ready(Chosen::Cancelled))));
        fake.give(Chosen::One("/own".into()));
        assert_eq!(path(&ctx, id("own"), false, Dialog::file), Some("/own".into()));
    }

    #[test]
    fn the_browse_button_s_key_belongs_to_its_field() {
        let field = id("field");
        assert_eq!(beside(field), field.with("browse"));
        assert_ne!(beside(field), beside(id("another")));
    }

    /// A dialog that answered between two frames is over: the next click opens another.
    #[test]
    fn a_dialog_answered_but_not_yet_polled_does_not_refuse_the_next() {
        let (ctx, _) = context();
        let first = Fake::default();
        assert!(start(&ctx, id("first"), || first.answer()));
        first.give(Chosen::Cancelled);
        let second = Fake::default();
        assert!(start(&ctx, id("second"), || second.answer()), "the first had answered");
        assert_eq!(take(&ctx, id("first")), None, "its answer is superseded");
        second.give(Chosen::One(PathBuf::from("b")));
        assert_eq!(take(&ctx, id("second")), Some(Chosen::One(PathBuf::from("b"))));
    }
}
