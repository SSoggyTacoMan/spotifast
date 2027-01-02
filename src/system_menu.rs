//! The system's own menu, where there is one.
//!
//! On macOS a right-click or a **More** button opens an `NSMenu`. Like
//! [`crate::system_sheet`], everything here but `macos.rs` is plain data, so
//! it compiles and is tested on every system; elsewhere, and in the demo, the
//! app draws its menus. [`crate::ui::menu`] describes a menu for both.
//!
//! Opening one does not wait. What is chosen arrives later on the main
//! thread, is kept in [`Menus`], and the app reads it on its next pass.

use std::sync::{Arc, Mutex};

use egui::{Id, Pos2, Rect, vec2};

use crate::ui::menu::Pick;

#[cfg(all(target_os = "macos", not(test)))]
#[path = "system_menu/macos.rs"]
mod platform;

/// Systems without these menus: never asked, because [`Menus::available`] is
/// false there.
#[cfg(not(any(target_os = "macos", test)))]
mod platform {
    pub fn open(
        _: Vec<super::Line>,
        _: egui::Pos2,
        _: bool,
        _: impl Fn(Option<usize>) + 'static,
    ) -> bool {
        false
    }
    pub fn dismiss() {}
}

/// Stands in for AppKit in tests: keeps the menu that is open, so a test can
/// choose from it. Each test has its own thread, and so its own menu.
#[cfg(test)]
pub(crate) mod platform {
    use std::cell::{Cell, RefCell};

    use super::Line;

    type Answer = Box<dyn Fn(Option<usize>)>;

    /// The menu that is open: its lines, where it is, and whether it is dark.
    #[derive(Clone, Debug)]
    pub struct Up {
        pub lines: Vec<Line>,
        pub at: egui::Pos2,
        pub dark: bool,
    }

    thread_local! {
        static UP: RefCell<Option<(Up, Answer)>> = const { RefCell::new(None) };
        static REFUSES: Cell<bool> = const { Cell::new(false) };
    }

    pub fn open(
        lines: Vec<Line>,
        at: egui::Pos2,
        dark: bool,
        answer: impl Fn(Option<usize>) + 'static,
    ) -> bool {
        if REFUSES.take() {
            return false;
        }
        UP.set(Some((Up { lines, at, dark }, Box::new(answer))));
        true
    }

    pub fn dismiss() {
        UP.take();
    }

    pub fn up() -> Option<Up> {
        UP.with_borrow(|up| up.as_ref().map(|(up, _)| up.clone()))
    }

    /// Chooses the item in `path`, a label in each menu on the way to it, or
    /// closes the menu without choosing when there is none.
    pub fn choose(path: &[&str]) {
        let (up, answer) = UP.take().expect("a menu is open");
        if !path.is_empty() {
            let tag = find(&up.lines, path).expect("an item that can be chosen");
            answer(Some(tag));
        }
        answer(None);
    }

    fn find(lines: &[Line], path: &[&str]) -> Option<usize> {
        let (first, rest) = path.split_first()?;
        lines.iter().find_map(|line| match line {
            Line::Item { label, tag, .. } if label == first && rest.is_empty() => *tag,
            Line::Submenu { label, lines, .. } if label == first => find(lines, rest),
            _ => None,
        })
    }

    /// The next menu has no window to open in.
    pub fn refuse() {
        REFUSES.set(true);
    }
}

/// A line of the menu. `symbol` names the SF Symbol before its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Item {
        label: String,
        symbol: Option<&'static str>,
        /// What choosing it answers. None when it cannot be chosen.
        tag: Option<usize>,
    },
    /// Words over the items, which cannot be chosen.
    Heading(String),
    Separator,
    Submenu {
        label: String,
        symbol: Option<&'static str>,
        lines: Vec<Line>,
    },
}

/// A menu to open.
#[derive(Clone, Debug)]
pub struct Request {
    /// The id it is drawn under when the system cannot show it.
    pub id: Id,
    /// Its top left corner, in egui's points.
    pub at: Pos2,
    pub lines: Vec<Line>,
    /// What each [`Line::Item`]'s tag does.
    pub picks: Vec<Pick>,
}

struct Open {
    id: u64,
    at: Pos2,
    picks: Vec<Pick>,
}

/// What happened to the menu since the app last asked.
#[derive(Debug, Default)]
pub struct News {
    /// What was chosen, and where the menu had been opened.
    pub chosen: Option<(Pick, Rect)>,
    pub closed: bool,
}

/// Which menu answered, and with what: none once it closed.
type Answered = (u64, Option<usize>);

/// The system's menu, and what was chosen from it.
pub struct Menus {
    /// This system has these menus.
    pub available: bool,
    open: Option<Open>,
    last: u64,
    answers: Arc<Mutex<Vec<Answered>>>,
}

// Off macOS this is what deriving would give.
#[allow(clippy::derivable_impls)]
impl Default for Menus {
    fn default() -> Self {
        Self {
            available: cfg!(all(target_os = "macos", not(test))),
            open: None,
            last: 0,
            answers: Arc::default(),
        }
    }
}

impl Menus {
    /// Opens `request`'s menu, in a window drawn at `zoom`. `wake` runs when
    /// something is chosen and when the menu closes. False when the system
    /// cannot show it.
    pub fn open(
        &mut self,
        request: Request,
        zoom: f32,
        dark: bool,
        wake: impl Fn() + 'static,
    ) -> bool {
        self.dismiss();
        self.last += 1;
        let id = self.last;
        let answers = Arc::clone(&self.answers);
        let up = platform::open(request.lines, request.at * zoom, dark, move |tag| {
            answers
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((id, tag));
            wake();
        });
        self.open = up.then_some(Open {
            id,
            at: request.at,
            picks: request.picks,
        });
        up
    }

    /// What was chosen from the menu, once. AppKit can report the choice
    /// before or after the menu closing, so a closed menu keeps its choices
    /// until one is made or another menu opens. A choice from an earlier menu
    /// is not used.
    pub fn news(&mut self) -> News {
        let answers = std::mem::take(
            &mut *self
                .answers
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        );
        let mut news = News::default();
        for (id, tag) in answers {
            let Some(open) = self.open.as_mut().filter(|open| open.id == id) else {
                continue;
            };
            let Some(tag) = tag else {
                news.closed = true;
                continue;
            };
            if tag < open.picks.len() {
                let pick = open.picks.swap_remove(tag);
                // Not empty: the share sheet would open beside the whole
                // window.
                news.chosen = Some((pick, Rect::from_min_size(open.at, vec2(1.0, 1.0))));
                open.picks.clear();
            }
        }
        news
    }

    /// Closes the menu without a choice.
    pub fn dismiss(&mut self) {
        if self.open.take().is_some() {
            platform::dismiss();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action;

    fn request(labels: &[&str]) -> Request {
        Request {
            id: Id::unique("test-menu"),
            at: egui::pos2(10.0, 20.0),
            lines: labels
                .iter()
                .enumerate()
                .map(|(tag, label)| Line::Item {
                    label: (*label).into(),
                    symbol: None,
                    tag: Some(tag),
                })
                .collect(),
            picks: labels
                .iter()
                .map(|label| Pick::from(Action::CopyText((*label).into())))
                .collect(),
        }
    }

    fn chosen(menus: &mut Menus) -> Option<String> {
        let (pick, at) = menus.news().chosen?;
        match pick.action(at) {
            Some(Action::CopyText(text)) => Some(text),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_choice_is_given_once_and_wakes_the_app() {
        let woken = Arc::new(Mutex::new(0));
        let wakes = Arc::clone(&woken);
        let mut menus = Menus::default();
        assert!(menus.open(request(&["a", "b"]), 2.0, true, move || {
            *wakes.lock().unwrap() += 1;
        }));
        let up = platform::up().expect("a menu");
        assert_eq!(up.at, egui::pos2(20.0, 40.0), "in the window's own points");
        assert!(up.dark);
        assert_eq!(chosen(&mut menus), None);
        platform::choose(&["b"]);
        assert_eq!(*woken.lock().unwrap(), 2);
        assert_eq!(chosen(&mut menus).as_deref(), Some("b"));
        assert_eq!(chosen(&mut menus), None);
    }

    #[test]
    fn a_choice_reported_after_the_menu_closed_still_counts() {
        let mut menus = Menus::default();
        assert!(menus.open(request(&["a"]), 1.0, false, || {}));
        let id = menus.last;
        menus.answers.lock().unwrap().push((id, None));
        let news = menus.news();
        assert!(news.closed && news.chosen.is_none());
        menus.answers.lock().unwrap().push((id, Some(0)));
        assert_eq!(chosen(&mut menus).as_deref(), Some("a"));
    }

    #[test]
    fn a_choice_from_another_menu_is_dropped() {
        let mut menus = Menus::default();
        assert!(menus.open(request(&["a"]), 1.0, false, || {}));
        platform::choose(&["a"]);
        assert!(menus.open(request(&["b"]), 1.0, false, || {}));
        assert_eq!(chosen(&mut menus), None);
        // Nor is a number the menu never had.
        let id = menus.last;
        menus.answers.lock().unwrap().push((id, Some(7)));
        assert_eq!(chosen(&mut menus), None);
    }

    #[test]
    fn a_menu_that_is_taken_down_or_refused_chooses_nothing() {
        let mut menus = Menus::default();
        assert!(menus.open(request(&["a"]), 1.0, false, || {}));
        menus.dismiss();
        assert!(platform::up().is_none());
        platform::refuse();
        assert!(!menus.open(request(&["a"]), 1.0, false, || {}));
        assert_eq!(chosen(&mut menus), None);
    }
}
