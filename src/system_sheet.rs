//! The system's own question sheet and share sheet, where there is one.
//!
//! On macOS a question the app asks before it deletes something is an
//! `NSAlert` attached to the window, and sharing opens the system's share
//! sheet. Everything here but `macos.rs` is plain data and decisions, so it
//! compiles and is tested on every system; elsewhere, and in the demo, the
//! app keeps its drawn dialogs and offers no share sheet.
//!
//! Neither call waits. A sheet's answer arrives later on the main thread,
//! is kept in [`Sheets`], and the app reads it on its next pass.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::model::Dialog;

#[cfg(all(target_os = "macos", not(test)))]
#[path = "system_sheet/macos.rs"]
pub(crate) mod platform;

/// Systems without these sheets: never asked, because [`Sheets::available`]
/// is false there.
#[cfg(not(any(target_os = "macos", test)))]
mod platform {
    pub fn ask(_: u64, _: &super::Question, _: impl Fn(Option<usize>) + 'static) -> bool {
        false
    }
    pub fn dismiss() {}
    pub fn share(_: &super::Shared, _: egui::Rect) {}
}

/// Stands in for AppKit in tests: keeps the sheet that is up, so a test can
/// answer it. Each test has its own thread, and so its own sheet.
#[cfg(test)]
pub(crate) mod platform {
    use std::cell::{Cell, RefCell};

    type Answer = Box<dyn Fn(Option<usize>)>;

    thread_local! {
        static UP: RefCell<Option<(super::Question, Answer)>> = const { RefCell::new(None) };
        static REFUSES: Cell<bool> = const { Cell::new(false) };
        static SHARED: RefCell<Vec<super::Shared>> = const { RefCell::new(Vec::new()) };
    }

    pub fn ask(
        _: u64,
        question: &super::Question,
        answer: impl Fn(Option<usize>) + 'static,
    ) -> bool {
        if REFUSES.take() {
            return false;
        }
        UP.set(Some((question.clone(), Box::new(answer))));
        true
    }

    pub fn dismiss() {
        UP.take();
    }

    pub fn share(what: &super::Shared, _: egui::Rect) {
        SHARED.with_borrow_mut(|shared| shared.push(what.clone()));
    }

    /// The question on the sheet that is up.
    pub fn up() -> Option<super::Question> {
        UP.with_borrow(|up| up.as_ref().map(|(question, _)| question.clone()))
    }

    /// Presses the button at `index`, or closes the sheet without one.
    pub fn press(index: Option<usize>) {
        let (_, answer) = UP.take().expect("a sheet is up");
        answer(index);
    }

    /// The next sheet has no window to go on.
    pub fn refuse() {
        REFUSES.set(true);
    }

    pub fn shared() -> Vec<super::Shared> {
        SHARED.take()
    }
}

/// What a button answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Do what was asked about.
    Yes,
    /// Add only the songs the playlist does not have.
    SkipDuplicates,
    /// Leave everything as it is.
    No,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub answer: Answer,
    /// It deletes or removes something.
    pub destructive: bool,
    pub enabled: bool,
}

/// The key that presses a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Return,
    Escape,
    None,
}

/// A yes-or-no question in words, however it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// The id of what it is about, so two questions in the same words about
    /// different playlists are not taken for one.
    pub about: String,
    pub title: String,
    pub paragraphs: Vec<String>,
    /// The main one first.
    pub buttons: Vec<Button>,
}

impl Question {
    /// Whether a yes deletes or removes something.
    pub fn deletes(&self) -> bool {
        self.buttons.iter().any(|button| button.destructive)
    }

    /// The key for the button at `index`. Return gives the safe answer where
    /// a yes deletes something, and the main one otherwise.
    pub fn key(&self, index: usize) -> Key {
        let Some(button) = self.buttons.get(index) else {
            return Key::None;
        };
        match (self.deletes(), button.answer) {
            (true, Answer::No) => Key::Return,
            (true, _) => Key::None,
            (false, Answer::No) => Key::Escape,
            (false, _) if index == 0 => Key::Return,
            (false, _) => Key::None,
        }
    }

    /// The button Escape has to press without it being that button's own
    /// key: a button takes one key, and the safe answer has Return.
    pub fn escape_presses(&self) -> Option<usize> {
        self.buttons.iter().enumerate().find_map(|(index, button)| {
            (button.answer == Answer::No && self.key(index) != Key::Escape).then_some(index)
        })
    }

    /// What pressing the button at `index` answers. A sheet that closed
    /// without one, or reports one it should not have, answers no.
    pub fn answer(&self, index: Option<usize>) -> Answer {
        index
            .and_then(|index| self.buttons.get(index))
            .filter(|button| button.enabled)
            .map_or(Answer::No, |button| button.answer)
    }
}

/// The button an `NSAlert` response stands for: AppKit counts them from
/// 1000. A sheet ended by the app instead has a response of zero or less.
pub fn pressed(response: isize) -> Option<usize> {
    usize::try_from(response.checked_sub(1000)?).ok()
}

/// What goes to the share sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shared {
    Link(String),
    File(PathBuf),
}

/// Where the share sheet points, in a view `height` points tall. `anchor`
/// counts from the top, as egui does; AppKit counts from the bottom unless
/// the view is flipped.
pub fn in_view(anchor: egui::Rect, height: f32, flipped: bool) -> egui::Rect {
    if flipped {
        return anchor;
    }
    egui::Rect::from_min_size(
        egui::pos2(anchor.left(), height - anchor.bottom()),
        anchor.size(),
    )
}

/// Opens the share sheet for `what` beside `anchor`, in window points. The
/// person picks who gets it there; nothing is sent before that.
pub fn share(what: &Shared, anchor: egui::Rect) {
    platform::share(what, anchor);
}

struct Asked {
    id: u64,
    question: Question,
    dialog: Dialog,
    /// Its sheet is on the window. False once the system could not show one,
    /// which leaves the question to the drawn dialog.
    up: bool,
}

/// Which question was answered, and with which button: none if it was closed.
type Answered = (u64, Option<usize>);

/// The question sheet, and the answers it has given.
pub struct Sheets {
    /// This system has these sheets.
    pub available: bool,
    asked: Option<Asked>,
    last: u64,
    answers: Arc<Mutex<Vec<Answered>>>,
}

// Off macOS this is what deriving would give.
#[allow(clippy::derivable_impls)]
impl Default for Sheets {
    fn default() -> Self {
        Self {
            available: cfg!(all(target_os = "macos", not(test))),
            asked: None,
            last: 0,
            answers: Arc::default(),
        }
    }
}

impl Sheets {
    /// Whether any question was put to the system and not settled yet.
    pub fn asking(&self) -> bool {
        self.asked.is_some()
    }

    /// Whether `question` has been put to the system.
    pub fn asked(&self, question: &Question) -> bool {
        self.asked
            .as_ref()
            .is_some_and(|asked| asked.question == *question)
    }

    /// Whether the system could not show `question`.
    pub fn refused(&self, question: &Question) -> bool {
        self.asked
            .as_ref()
            .is_some_and(|asked| !asked.up && asked.question == *question)
    }

    /// Puts `question`, which `dialog` asks, on the window. `wake` runs when
    /// it is answered.
    pub fn ask(&mut self, question: Question, dialog: Dialog, wake: impl Fn() + 'static) {
        self.dismiss();
        self.last += 1;
        let id = self.last;
        let answers = Arc::clone(&self.answers);
        let up = platform::ask(id, &question, move |index| {
            answers
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((id, index));
            wake();
        });
        self.asked = Some(Asked {
            id,
            question,
            dialog,
            up,
        });
    }

    /// The answer to the question `showing`, once, with the dialog that
    /// asked it. A sheet whose question is no longer the one showing is
    /// taken down, and its answer is not used.
    pub fn take_answer(&mut self, showing: Option<&Question>) -> Option<(Dialog, Answer)> {
        let answers = std::mem::take(
            &mut *self
                .answers
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        let asked = self.asked.as_ref()?;
        if showing != Some(&asked.question) {
            self.dismiss();
            return None;
        }
        let (_, index) = answers.into_iter().find(|(id, _)| *id == asked.id)?;
        let asked = self.asked.take()?;
        let answer = asked.question.answer(index);
        Some((asked.dialog, answer))
    }

    /// Takes the sheet down without an answer. Its question is asked again
    /// if its dialog is still open.
    pub fn dismiss(&mut self) {
        if self.asked.take().is_some_and(|asked| asked.up) {
            platform::dismiss();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(label: &str, answer: Answer, destructive: bool) -> Button {
        Button {
            label: label.into(),
            answer,
            destructive,
            enabled: true,
        }
    }

    fn question(about: &str, destructive: bool) -> Question {
        Question {
            about: about.into(),
            title: "Sure?".into(),
            paragraphs: vec!["Really.".into()],
            buttons: vec![
                button("Do it", Answer::Yes, destructive),
                button("Cancel", Answer::No, false),
            ],
        }
    }

    #[test]
    fn return_never_deletes_and_escape_always_cancels() {
        let deletes = question("a", true);
        assert_eq!(deletes.key(0), Key::None);
        assert_eq!(deletes.key(1), Key::Return);
        assert_eq!(deletes.escape_presses(), Some(1));

        let harmless = question("a", false);
        assert_eq!(harmless.key(0), Key::Return);
        assert_eq!(harmless.key(1), Key::Escape);
        assert_eq!(harmless.escape_presses(), None);
        assert_eq!(harmless.key(2), Key::None);
    }

    #[test]
    fn only_an_enabled_button_says_yes() {
        let mut asked = question("a", true);
        assert_eq!(asked.answer(pressed(1000)), Answer::Yes);
        assert_eq!(asked.answer(pressed(1001)), Answer::No);
        for response in [1002, 0, -1000, -1001, isize::MIN] {
            assert_eq!(asked.answer(pressed(response)), Answer::No, "{response}");
        }
        asked.buttons[0].enabled = false;
        assert_eq!(asked.answer(Some(0)), Answer::No);
    }

    #[test]
    fn the_share_sheet_points_at_the_same_place_in_either_kind_of_view() {
        let anchor = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(30.0, 40.0));
        assert_eq!(in_view(anchor, 500.0, true), anchor);
        assert_eq!(
            in_view(anchor, 500.0, false),
            egui::Rect::from_min_size(egui::pos2(10.0, 440.0), egui::vec2(30.0, 40.0))
        );
    }

    #[test]
    fn an_answer_is_given_once_and_wakes_the_app() {
        let woken = Arc::new(Mutex::new(0));
        let mut sheets = Sheets::default();
        let asked = question("a", true);
        let wakes = Arc::clone(&woken);
        sheets.ask(asked.clone(), Dialog::ConfirmClearLyrics, move || {
            *wakes.lock().unwrap() += 1;
        });
        assert!(sheets.asked(&asked) && !sheets.refused(&asked));
        assert!(sheets.take_answer(Some(&asked)).is_none());
        platform::press(Some(0));
        assert_eq!(*woken.lock().unwrap(), 1);
        assert!(matches!(
            sheets.take_answer(Some(&asked)),
            Some((Dialog::ConfirmClearLyrics, Answer::Yes))
        ));
        assert!(!sheets.asking());
        assert!(sheets.take_answer(Some(&asked)).is_none());
    }

    /// A yes that arrives after its dialog went away, at sign-out say, must
    /// not delete anything.
    #[test]
    fn an_answer_to_a_question_no_longer_showing_is_dropped() {
        for showing in [None, Some(question("b", true))] {
            let mut sheets = Sheets::default();
            sheets.ask(question("a", true), Dialog::ConfirmClearLyrics, || {});
            platform::press(Some(0));
            assert!(sheets.take_answer(showing.as_ref()).is_none());
            assert!(!sheets.asking());
        }
    }

    #[test]
    fn a_question_that_goes_away_takes_its_sheet_down() {
        let mut sheets = Sheets::default();
        sheets.ask(question("a", true), Dialog::ConfirmClearLyrics, || {});
        assert!(platform::up().is_some());
        assert!(sheets.take_answer(None).is_none());
        assert!(platform::up().is_none());
    }

    #[test]
    fn a_sheet_the_system_cannot_show_is_refused() {
        platform::refuse();
        let mut sheets = Sheets::default();
        let asked = question("a", true);
        sheets.ask(asked.clone(), Dialog::ConfirmClearLyrics, || {});
        assert!(sheets.refused(&asked));
        assert!(!sheets.refused(&question("b", true)));
        assert!(sheets.take_answer(Some(&asked)).is_none());
        assert!(sheets.refused(&asked), "it stays with the drawn dialog");
    }
}
