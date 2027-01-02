//! The questions asked before something is deleted, removed or added twice:
//! their words, their buttons and what each answer does. macOS shows them as
//! a sheet on the window ([`crate::system_sheet`]); everywhere else, and in
//! the demo, [`draw`] does.

use egui::{Align, Layout};

use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{Action, Dialog};
use crate::system_sheet::{Answer, Button, Question};
use crate::theme;

/// The question `dialog` asks, or `None` for a dialog that is not one.
pub(crate) fn question(dialog: &Dialog, locale: Locale) -> Option<Question> {
    let button = |label: std::borrow::Cow<'static, str>, answer| Button {
        label: label.into_owned(),
        answer,
        destructive: false,
        enabled: true,
    };
    let deletes = |label| Button {
        destructive: true,
        ..button(label, Answer::Yes)
    };
    let cancel = || button(gettext(locale, "Cancel"), Answer::No);
    Some(match dialog {
        Dialog::ConfirmDeletePlaylist { id, name, owned } => {
            let (title, body, yes) = if *owned {
                (
                    gettext(locale, "Delete playlist?"),
                    // Translators: {name} is a playlist name.
                    gettext(
                        locale,
                        "Delete “{name}”? You can recover it from Spotify for 90 days.",
                    ),
                    gettext(locale, "Delete"),
                )
            } else {
                (
                    gettext(locale, "Remove from Your Library?"),
                    // Translators: {name} is a playlist name.
                    gettext(locale, "“{name}” will no longer appear in Your Library."),
                    gettext(locale, "Remove"),
                )
            };
            Question {
                about: id.clone(),
                title: title.into_owned(),
                paragraphs: vec![body.replace("{name}", name)],
                buttons: vec![deletes(yes), cancel()],
            }
        }
        Dialog::ConfirmClearLyrics => Question {
            about: String::new(),
            title: gettext(locale, "Clear saved lyrics?").into_owned(),
            paragraphs: vec![
                gettext(
                    locale,
                    "Every saved lyric and translation is deleted. Translating a song again uses your allowance again.",
                )
                .into_owned(),
            ],
            buttons: vec![deletes(gettext(locale, "Clear")), cancel()],
        },
        Dialog::ConfirmPlaylistDuplicates {
            playlist_id,
            playlist_name,
            items,
            duplicate_uris,
            duplicate_check_complete,
            ..
        } => Question {
            about: playlist_id.clone(),
            title: if items.len() > 1 {
                gettext(locale, "Songs already in this playlist")
            } else {
                gettext(locale, "Song already in this playlist")
            }
            .into_owned(),
            paragraphs: vec![super::dialogs::duplicate_message(
                locale,
                playlist_name,
                items,
                duplicate_uris,
            )],
            buttons: vec![
                button(gettext(locale, "Add anyway"), Answer::Yes),
                Button {
                    enabled: *duplicate_check_complete,
                    ..button(gettext(locale, "Skip duplicates"), Answer::SkipDuplicates)
                },
                cancel(),
            ],
        },
        Dialog::HideSoloist => Question {
            about: String::new(),
            title: gettext(locale, "Hide this computer from others?").into_owned(),
            paragraphs: vec![
                gettext(
                    locale,
                    "Everyone on your network can see Soloist as a speaker and play to it. Hidden, only your own Spotify devices list it. Your music plays as before.",
                )
                .into_owned(),
                if cfg!(windows) {
                    gettext(
                        locale,
                        "Windows will ask for permission, because this adds a firewall rule for Soloist only.",
                    )
                } else {
                    gettext(
                        locale,
                        "Your system will ask for an administrator's password, because this adds a firewall rule for Soloist only.",
                    )
                }
                .into_owned(),
                gettext(
                    locale,
                    "You can undo it in Settings, under Spotify Soloist.",
                )
                .into_owned(),
            ],
            buttons: vec![
                button(gettext(locale, "Hide"), Answer::Yes),
                button(gettext(locale, "Not now"), Answer::No),
            ],
        },
        _ => return None,
    })
}

/// What `answer` to the question `dialog` asks does.
pub(crate) fn actions(dialog: &Dialog, answer: Answer) -> Vec<Action> {
    match (dialog, answer) {
        (Dialog::ConfirmDeletePlaylist { id, .. }, Answer::Yes) => {
            vec![Action::DeletePlaylist(id.clone())]
        }
        (Dialog::ConfirmClearLyrics, Answer::Yes) => {
            vec![Action::ClearLyricsCache, Action::CloseDialog]
        }
        (Dialog::HideSoloist, Answer::Yes) => vec![Action::HideSoloist(true)],
        (
            Dialog::ConfirmPlaylistDuplicates {
                playlist_id,
                playlist_name,
                items,
                position,
                ..
            },
            Answer::Yes,
        ) => vec![Action::ConfirmAddToPlaylist {
            playlist_id: playlist_id.clone(),
            playlist_name: playlist_name.clone(),
            items: items.clone(),
            position: *position,
        }],
        (
            Dialog::ConfirmPlaylistDuplicates {
                playlist_id,
                playlist_name,
                items,
                position,
                duplicate_uris,
                ..
            },
            Answer::SkipDuplicates,
        ) => vec![Action::SkipPlaylistDuplicates {
            playlist_id: playlist_id.clone(),
            playlist_name: playlist_name.clone(),
            items: items.clone(),
            position: *position,
            duplicate_uris: duplicate_uris.clone(),
        }],
        _ => vec![Action::CloseDialog],
    }
}

/// Whether the system shows `question` instead of a drawn dialog. Asks it to
/// the first time.
pub(super) fn in_sheet(app: &mut App, question: &Question) -> bool {
    if !app.system_sheets() || app.sheets.refused(question) {
        return false;
    }
    if !app.sheets.asked(question) {
        app.actions.push(Action::AskInSheet);
    }
    true
}

/// The body of the drawn dialog for `question`, which `dialog` asks.
pub(super) fn draw(app: &mut App, ui: &mut egui::Ui, dialog: &Dialog, question: &Question) {
    let palette = app.palette;
    theme::text(ui, &question.title, theme::bold(20.0), palette.text);
    let gap = if question.paragraphs.len() > 1 {
        10.0
    } else {
        8.0
    };
    for text in &question.paragraphs {
        ui.add_space(gap);
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(theme::regular(14.0))
                    .color(palette.secondary),
            )
            .wrap(),
        );
    }
    ui.add_space(20.0);
    // Three buttons can be wider than the dialog in some languages.
    let wraps = question.buttons.len() > 2;
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center).with_main_wrap(wraps),
        |ui| {
            for (index, button) in question.buttons.iter().enumerate() {
                let pill =
                    |ui: &mut egui::Ui| theme::pill_button(ui, &palette, &button.label, index == 0);
                let response = if button.enabled {
                    pill(ui)
                } else {
                    ui.add_enabled_ui(false, pill).inner
                };
                if response.clicked() {
                    app.actions.extend(actions(dialog, button.answer));
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::{PlayableItem, Track};
    use crate::system_sheet::Key;

    fn playlist(owned: bool) -> Dialog {
        Dialog::ConfirmDeletePlaylist {
            id: "pl1".into(),
            name: "Long Way Home".into(),
            owned,
        }
    }

    fn duplicates(complete: bool) -> Dialog {
        let song = |id: &str| {
            PlayableItem::Track(Track {
                uri: format!("spotify:track:{id}"),
                name: id.into(),
                ..Default::default()
            })
        };
        Dialog::ConfirmPlaylistDuplicates {
            playlist_id: "pl1".into(),
            playlist_name: "Long Way Home".into(),
            items: vec![song("honey"), song("new")],
            position: Some(3),
            duplicate_uris: vec!["spotify:track:honey".into()],
            duplicate_check_complete: complete,
        }
    }

    fn asks(dialog: &Dialog) -> Question {
        question(dialog, Locale::English).expect("a question")
    }

    #[test]
    fn deleting_and_removing_a_playlist_say_which_it_is() {
        let asked = asks(&playlist(true));
        assert_eq!(asked.title, "Delete playlist?");
        assert_eq!(
            asked.paragraphs,
            ["Delete “Long Way Home”? You can recover it from Spotify for 90 days."]
        );
        assert_eq!(asked.buttons[0].label, "Delete");

        let asked = asks(&playlist(false));
        assert_eq!(asked.title, "Remove from Your Library?");
        assert_eq!(asked.buttons[0].label, "Remove");
    }

    /// Return is the key people press without reading.
    #[test]
    fn return_cancels_whatever_deletes_something() {
        for dialog in [playlist(true), playlist(false), Dialog::ConfirmClearLyrics] {
            let asked = asks(&dialog);
            assert!(asked.buttons[0].destructive, "{dialog:?}");
            assert_eq!(asked.key(0), Key::None, "{dialog:?}");
            assert_eq!(asked.buttons[1].answer, Answer::No, "{dialog:?}");
            assert_eq!(asked.key(1), Key::Return, "{dialog:?}");
            assert_eq!(asked.escape_presses(), Some(1), "{dialog:?}");
        }
        for dialog in [Dialog::HideSoloist, duplicates(true)] {
            let asked = asks(&dialog);
            let last = asked.buttons.len() - 1;
            assert!(!asked.deletes(), "{dialog:?}");
            assert_eq!(asked.key(0), Key::Return, "{dialog:?}");
            assert_eq!(asked.key(last), Key::Escape, "{dialog:?}");
        }
    }

    #[test]
    fn each_answer_does_what_its_button_says() {
        assert!(matches!(
            actions(&playlist(true), Answer::Yes).as_slice(),
            [Action::DeletePlaylist(id)] if id == "pl1"
        ));
        assert!(matches!(
            actions(&Dialog::ConfirmClearLyrics, Answer::Yes).as_slice(),
            [Action::ClearLyricsCache, Action::CloseDialog]
        ));
        assert!(matches!(
            actions(&Dialog::HideSoloist, Answer::Yes).as_slice(),
            [Action::HideSoloist(true)]
        ));
        assert!(matches!(
            actions(&duplicates(true), Answer::Yes).as_slice(),
            [Action::ConfirmAddToPlaylist { items, position: Some(3), .. }] if items.len() == 2
        ));
        assert!(matches!(
            actions(&duplicates(true), Answer::SkipDuplicates).as_slice(),
            [Action::SkipPlaylistDuplicates { duplicate_uris, .. }] if duplicate_uris.len() == 1
        ));
        for dialog in [
            playlist(true),
            Dialog::ConfirmClearLyrics,
            Dialog::HideSoloist,
            duplicates(true),
        ] {
            assert!(
                matches!(
                    actions(&dialog, Answer::No).as_slice(),
                    [Action::CloseDialog]
                ),
                "{dialog:?}"
            );
        }
    }

    /// Skipping is offered only once every song of the playlist was compared.
    #[test]
    fn skipping_duplicates_waits_for_the_whole_playlist() {
        assert!(asks(&duplicates(true)).buttons[1].enabled);
        let asked = asks(&duplicates(false));
        assert!(!asked.buttons[1].enabled);
        assert_eq!(asked.answer(Some(1)), Answer::No);
    }

    #[test]
    fn other_dialogs_ask_nothing() {
        for dialog in [Dialog::Shortcuts, Dialog::Palette, Dialog::PremiumNeeded] {
            assert!(question(&dialog, Locale::English).is_none(), "{dialog:?}");
        }
    }
}
