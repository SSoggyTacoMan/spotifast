//! Modal dialogs: playlist details, confirmations, shortcuts.

use egui::{Align, CornerRadius, Frame, Layout, Margin};

use crate::app::App;
use crate::i18n::{Locale, gettext, ngettext};
use crate::model::{Action, Dialog};
use crate::theme;

pub fn show(app: &mut App, ctx: &egui::Context) {
    // The cover is the one dialog drawn here without fastframe-ui's frame.
    super::return_focus(
        ctx,
        egui::Id::unique("cover-art"),
        matches!(app.dialog, Some(Dialog::CoverArt { .. })),
    );
    let Some(dialog) = app.dialog.clone() else {
        return;
    };
    if let Dialog::CoverArt { url, shown, title } = &dialog {
        cover_art(app, ctx, url, shown.as_deref(), title);
        return;
    }
    // The palette draws its own modal, in `super::palette`. An ordinary
    // dialog's frame here would put a second dimmed backdrop and an empty
    // panel underneath it.
    if matches!(dialog, Dialog::Palette) {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    // fastframe-ui's dialog: the look's surface, scrim, Escape and
    // click-outside closing, and focus kept inside.
    let mut open = true;
    let done = std::cell::Cell::new(false);
    let mut builder = fastframe_ui::Dialog::new("dialog")
        .width(420.0 + 48.0)
        .padding(24.0)
        .close_button(false)
        .centered()
        .entrance(fastframe_ui::DialogEntrance::FadeSlide);
    if matches!(dialog, Dialog::Shortcuts) {
        // The shortcuts list is longer than a short window is tall. Done
        // sits in the dialog's footer, which stays in view while the list
        // scrolls above it.
        builder = builder.footer(|ui| {
            buttons(ui, |ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Done"), true).clicked() {
                    done.set(true);
                }
            });
        });
    }
    let response = builder.show(ctx, &mut open, |ui| {
            ui.set_width(420.0);
            match dialog {
                // Drawn by cover_art above.
                Dialog::CoverArt { .. } => {}
                // Unreachable: returned early above. `super::palette` draws it.
                Dialog::Palette => {}
                Dialog::PersonalAppIntro => {
                    theme::text(ui, gettext(locale, "Register RustiSpot with Spotify"), theme::bold(20.0), palette.text);
                    ui.add_space(12.0);
                    ui.add(egui::Label::new(egui::RichText::new(gettext(locale, "You're on the shared sign-in RustiSpot used before. RustiSpot no longer offers it, and Spotify can stop accepting it at any time. Register RustiSpot so nothing stops your music. It takes about two minutes.")).font(theme::regular(14.0)).color(palette.secondary)).wrap());
                    ui.add_space(10.0);
                    ui.add_space(8.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Register RustiSpot"), true).clicked() {
                            app.actions.push(Action::OpenPersonalAppSetup);
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Not now"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::HideSoloist => hide_soloist(app, ui),
                Dialog::ConfirmClearLyrics => clear_lyrics(app, ui),
                Dialog::TranslateLyrics(_) => translate_lyrics(app, ui),
                Dialog::ShareLyrics(_) => super::share::dialog(app, ui),
                Dialog::CreatePlaylist { .. } => create_playlist(app, ui),
                Dialog::EditPlaylist { .. } => edit_playlist(app, ui),
                Dialog::ConfirmDeletePlaylist { id, name, owned } => {
                    theme::text(
                        ui,
                        if owned {
                            gettext(locale, "Delete playlist?")
                        } else {
                            gettext(locale, "Remove from Your Library?")
                        },
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    let body = if owned {
                        // Translators: {name} is a playlist name.
                        gettext(locale, "Delete “{name}”? You can recover it from Spotify for 90 days.")
                    } else {
                        // Translators: {name} is a playlist name.
                        gettext(locale, "“{name}” will no longer appear in Your Library.")
                    }
                    .replace("{name}", &name);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(
                            ui,
                            &palette,
                            &if owned {
                                gettext(locale, "Delete")
                            } else {
                                gettext(locale, "Remove")
                            },
                            true,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::DeletePlaylist(id.clone()));
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::ConfirmPlaylistDuplicates {
                    playlist_id,
                    playlist_name,
                    items,
                    position,
                    duplicate_uris,
                    duplicate_check_complete,
                } => {
                    let multiple = items.len() > 1;
                    theme::text(
                        ui,
                        if multiple {
                            gettext(locale, "Songs already in this playlist")
                        } else {
                            gettext(locale, "Song already in this playlist")
                        },
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    let body = duplicate_message(locale, &playlist_name, &items, &duplicate_uris);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(body)
                                .font(theme::regular(14.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                        Layout::right_to_left(Align::Center).with_main_wrap(true),
                        |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Add anyway"), true).clicked() {
                            app.actions.push(Action::ConfirmAddToPlaylist {
                                playlist_id: playlist_id.clone(),
                                playlist_name: playlist_name.clone(),
                                items: items.clone(),
                                position,
                            });
                        }
                        if ui.add_enabled_ui(duplicate_check_complete, |ui| {
                            theme::pill_button(ui, &palette, &gettext(locale, "Skip duplicates"), false)
                        }).inner.clicked() {
                            app.actions.push(Action::SkipPlaylistDuplicates {
                                playlist_id: playlist_id.clone(),
                                playlist_name: playlist_name.clone(),
                                items: items.clone(),
                                position,
                                duplicate_uris: duplicate_uris.clone(),
                            });
                        }
                        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
                Dialog::Shortcuts => {
                    theme::text(ui, gettext(locale, "Keyboard shortcuts"), theme::bold(20.0), palette.text);
                    ui.add_space(12.0);
                    // `theme::text` truncates, which in a grid makes each cell
                    // claim almost no width and turns "Ctrl+Shift+A" into
                    // "Ctrl…". A shortcut is unusable when abbreviated, so
                    // the keys are sized to their content and the
                    // descriptions wrap in the width that leaves them.
                    let shortcuts = super::keys::shortcuts(locale);
                    let keys_width = shortcuts
                        .iter()
                        .map(|(keys, _)| {
                            ui.painter()
                                .layout_no_wrap(
                                    keys.to_string(),
                                    theme::semibold(13.0),
                                    palette.text,
                                )
                                .size()
                                .x
                        })
                        .fold(0.0, f32::max);
                    let description_width = (ui.available_width() - keys_width - 24.0).max(120.0);
                    let cell = |ui: &mut egui::Ui, text: &str, font: egui::FontId, color, width| {
                        let galley =
                            ui.painter()
                                .layout(text.to_owned(), font, color, width);
                        ui.add(egui::Label::new(galley).selectable(false));
                    };
                    // The list scrolls in the room the dialog's body has
                    // left, above the footer that holds Done.
                    let room = ui.clip_rect().bottom() - ui.cursor().top() - 1.0;
                    crate::autoscroll::show(
                        ui,
                        // egui's own salt for a scroll area that names none.
                        "scroll_area",
                        egui::ScrollArea::vertical()
                        .max_height(room.max(120.0))
                        .auto_shrink([false, true]),
                        egui::Vec2b::new(false, true),
                        |ui| {
                            egui::Grid::new("shortcuts")
                                .num_columns(2)
                                .spacing([24.0, 8.0])
                                .show(ui, |ui| {
                                    for (keys, description) in &shortcuts {
                                        cell(
                                            ui,
                                            keys,
                                            theme::semibold(13.0),
                                            palette.text,
                                            f32::INFINITY,
                                        );
                                        cell(
                                            ui,
                                            description,
                                            theme::regular(13.5),
                                            palette.secondary,
                                            description_width,
                                        );
                                        ui.end_row();
                                    }
                                });
                        },
                    );
                }
                Dialog::PremiumNeeded => {
                    theme::text(
                        ui,
                        gettext(locale, "This account cannot play music here"),
                        theme::bold(20.0),
                        palette.text,
                    );
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(gettext(
                                locale,
                                "Playback needs Spotify Premium. Free accounts can browse and search, but cannot play music through RustiSpot.",
                            ))
                            .font(theme::regular(14.0))
                            .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(20.0);
                    buttons(ui, |ui| {
                        if theme::pill_button(ui, &palette, &gettext(locale, "OK"), true).clicked() {
                            app.actions.push(Action::CloseDialog);
                        }
                    });
                }
            }
        });
    if let Some(surface) = &response.response {
        app.dialog_rect = Some(surface.rect);
    }
    if response.closed || !open || done.get() {
        app.actions.push(Action::CloseDialog);
    }
}

// Keep button rows content-sized when the shared modal area last held a taller dialog.
/// What hiding Soloist does and takes, before the system's own question.
fn clear_lyrics(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    theme::text(
        ui,
        gettext(locale, "Clear saved lyrics?"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(8.0);
    let body = gettext(
        locale,
        "Every saved lyric and translation is deleted. Translating a song again uses your allowance again.",
    );
    ui.add(
        egui::Label::new(
            egui::RichText::new(body)
                .font(theme::regular(14.0))
                .color(palette.secondary),
        )
        .wrap(),
    );
    ui.add_space(20.0);
    buttons(ui, |ui| {
        if theme::pill_button(ui, &palette, &gettext(locale, "Clear"), true).clicked() {
            app.actions.push(Action::ClearLyricsCache);
            app.actions.push(Action::CloseDialog);
        }
        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
            app.actions.push(Action::CloseDialog);
        }
    });
}

fn hide_soloist(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    theme::text(
        ui,
        gettext(locale, "Hide this computer from others?"),
        theme::bold(20.0),
        palette.text,
    );
    let says = if cfg!(windows) {
        gettext(
            locale,
            "Windows will ask for permission, because this adds a firewall rule for Soloist only.",
        )
    } else {
        gettext(
            locale,
            "Your system will ask for an administrator's password, because this adds a firewall rule for Soloist only.",
        )
    };
    for text in [
        gettext(
            locale,
            "Everyone on your network can see Soloist as a speaker and play to it. Hidden, only your own Spotify devices list it. Your music plays as before.",
        ),
        says,
        gettext(
            locale,
            "You can undo it in Settings, under Spotify Soloist.",
        ),
    ] {
        ui.add_space(10.0);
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
    buttons(ui, |ui| {
        if theme::pill_button(ui, &palette, &gettext(locale, "Hide"), true).clicked() {
            app.actions.push(Action::HideSoloist(true));
        }
        if theme::pill_button(ui, &palette, &gettext(locale, "Not now"), false).clicked() {
            app.actions.push(Action::CloseDialog);
        }
    });
}

/// What is wrong with the key or the language, in the dialog's words.
fn translation_problem(
    setup: &crate::model::TranslationSetup,
    mistyped: bool,
    locale: crate::i18n::Locale,
) -> Option<std::borrow::Cow<'static, str>> {
    use crate::lyrics::translate::Failure;
    match setup.failure {
        _ if mistyped => Some(gettext(locale, "That does not look like a key.")),
        Some(Failure::KeyRefused) => {
            // Translators: {service} is DeepL or Google Cloud Translation.
            Some(
                gettext(locale, "{service} did not accept this key.")
                    .replace("{service}", setup.translator.name())
                    .into(),
            )
        }
        Some(Failure::Language) => {
            // Translators: {service} is DeepL or Google Cloud Translation.
            Some(
                gettext(locale, "{service} cannot translate into this language.")
                    .replace("{service}", setup.translator.name())
                    .into(),
            )
        }
        _ => None,
    }
}

/// Who translates lyrics, into what and with which key, and what they are
/// sent. Nothing is sent before this is answered.
fn translate_lyrics(app: &mut App, ui: &mut egui::Ui) {
    use crate::lyrics::translate::{Failure, LANGUAGES, target, valid_key};
    use crate::settings::LyricsTranslator;
    let palette = app.palette;
    let locale = app.locale;
    let Some(Dialog::TranslateLyrics(setup)) = &mut app.dialog else {
        return;
    };
    let paragraph = |ui: &mut egui::Ui, text: &str, color| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(theme::regular(13.5))
                    .color(color),
            )
            .wrap(),
        );
    };
    let caption = |ui: &mut egui::Ui, text: &str| {
        ui.add_space(12.0);
        theme::text(ui, text, theme::medium(13.0), palette.secondary);
        ui.add_space(2.0);
    };
    theme::text(
        ui,
        gettext(locale, "Translate lyrics"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(8.0);
    // Translators: {service} is DeepL or Google Cloud Translation.
    let sends = gettext(
        locale,
        "The words of each song you read are sent to {service} under your own key, and nothing about you or your account. Translations are kept on this computer.",
    );
    paragraph(
        ui,
        &sends.replace("{service}", setup.translator.name()),
        palette.secondary,
    );

    caption(ui, &gettext(locale, "Translate with"));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for translator in LyricsTranslator::ALL {
            let chosen = setup.translator == translator;
            if theme::soft_button(ui, &palette, None, translator.name(), chosen).clicked()
                && !chosen
            {
                setup.translator = translator;
                setup.key.clear();
                setup.failure = None;
            }
        }
    });
    caption(ui, &gettext(locale, "Translate into"));
    let into = egui::ComboBox::from_id_salt("translate-into")
        .selected_text(target(&setup.to).name)
        .width(220.0)
        .height(280.0)
        .show_ui(ui, |ui| {
            for language in &LANGUAGES {
                let chosen = setup.to == language.tag;
                if ui.selectable_label(chosen, language.name).clicked() {
                    setup.to = language.tag.to_owned();
                    if setup.failure == Some(Failure::Language) {
                        setup.failure = None;
                    }
                }
            }
        });
    theme::name_control(ui.ctx(), &into.response, &gettext(locale, "Translate into"));
    caption(ui, &gettext(locale, "Your key"));
    let hint = if setup.failure == Some(Failure::NoKey) {
        gettext(locale, "Paste it here")
    } else {
        gettext(locale, "Leave empty to use the saved key")
    };
    let field = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            super::widgets::text_edit(
                ui,
                locale,
                egui::TextEdit::singleline(&mut setup.key)
                    .id(egui::Id::unique("translation-key"))
                    .password(true)
                    .hint_text(egui::RichText::new(hint.as_ref()).color(palette.dim))
                    .font(theme::regular(14.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    if ui.memory(|memory| memory.focused().is_none()) {
        field.request_focus();
    }
    if field.changed() && setup.failure != Some(Failure::NoKey) {
        setup.failure = None;
    }
    let typed = setup.key.trim();
    let saved = typed.is_empty() && setup.failure != Some(Failure::NoKey);
    let usable = saved || valid_key(typed);
    let mistyped = !usable && !typed.is_empty();
    let problem = translation_problem(setup, mistyped, locale);
    ui.add_space(4.0);
    if let Some(problem) = problem {
        paragraph(ui, &problem, palette.danger);
    } else {
        let (label, url) = match setup.translator {
            LyricsTranslator::DeepL => (
                gettext(locale, "Get a free DeepL key"),
                "https://www.deepl.com/pro-api",
            ),
            LyricsTranslator::Google => (
                gettext(locale, "How to get a Google key"),
                "https://cloud.google.com/translate/docs/setup",
            ),
        };
        if theme::link(ui, label, theme::medium(13.0), palette.accent)
            .on_hover_text(url)
            .clicked()
        {
            app.actions.push(Action::OpenUrl(url.into()));
        }
    }
    ui.add_space(18.0);
    let submit = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    let mut answer = setup.clone();
    answer.key = typed.to_owned();
    buttons(ui, |ui| {
        let translate = ui
            .add_enabled_ui(usable, |ui| {
                theme::pill_button(ui, &palette, &gettext(locale, "Translate"), true).clicked()
            })
            .inner;
        if (translate || submit) && usable {
            app.actions.push(Action::SetUpTranslation(answer));
        }
        if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
            app.actions.push(Action::CloseDialog);
        }
    });
}

pub(super) fn buttons(ui: &mut egui::Ui, add_buttons: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        Layout::right_to_left(Align::Center),
        add_buttons,
    );
}

fn duplicate_message(
    locale: Locale,
    playlist_name: &str,
    items: &[crate::api::models::PlayableItem],
    duplicate_uris: &[String],
) -> String {
    let mut seen = std::collections::HashSet::new();
    let names: Vec<&str> = items
        .iter()
        .filter(|item| duplicate_uris.iter().any(|uri| uri == item.uri()))
        .map(crate::api::models::PlayableItem::name)
        .filter(|name| seen.insert(*name))
        .collect();
    let one_item = items.len() == 1;
    let message = match names.as_slice() {
        [] if one_item => {
            // Translators: {playlist} is a playlist name.
            gettext(
                locale,
                "This song is already in “{playlist}”. Add it again?",
            )
        }
        [] => {
            // Translators: {playlist} is a playlist name.
            gettext(
                locale,
                "This song is already in “{playlist}”. Add them anyway?",
            )
        }
        [name] if one_item => {
            // Translators: {name} is a song name and {playlist} a playlist name.
            gettext(locale, "“{name}” is already in “{playlist}”. Add it again?")
                .replace("{name}", name)
                .into()
        }
        [name] => {
            // Translators: {name} is a song name and {playlist} a playlist name.
            gettext(
                locale,
                "“{name}” is already in “{playlist}”. Add them anyway?",
            )
            .replace("{name}", name)
            .into()
        }
        [first, second] => {
            // Translators: {first} and {second} are song names, {playlist} a playlist name.
            gettext(
                locale,
                "“{first}” and “{second}” are already in “{playlist}”. Add them anyway?",
            )
            .replace("{first}", first)
            .replace("{second}", second)
            .into()
        }
        [first, second, rest @ ..] => ngettext(
            locale,
            // Translators: {first} and {second} are song names, {count} is how many more songs are already in the playlist, and {playlist} is a playlist name.
            "“{first}”, “{second}”, and {count} more are already in “{playlist}”. Add them anyway?",
            "“{first}”, “{second}”, and {count} more are already in “{playlist}”. Add them anyway?",
            rest.len() as u32,
        )
        .replace("{first}", first)
        .replace("{second}", second)
        .replace("{count}", &rest.len().to_string())
        .into(),
    };
    message.replace("{playlist}", playlist_name)
}

fn text_field(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    id: &str,
    text: &mut String,
    hint: &str,
    focus: bool,
) -> egui::Response {
    let response = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            super::widgets::text_edit(
                ui,
                locale,
                egui::TextEdit::singleline(text)
                    .id(egui::Id::unique(id))
                    .hint_text(egui::RichText::new(hint).color(palette.dim))
                    .font(theme::regular(14.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    if focus && ui.memory(|memory| memory.focused().is_none()) {
        response.request_focus();
    }
    response
}

fn create_playlist(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let busy = app.playlist_busy;
    let Some(Dialog::CreatePlaylist {
        name,
        public,
        add_uris,
    }) = &mut app.dialog
    else {
        return;
    };
    theme::text(
        ui,
        gettext(locale, "New playlist"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(12.0);
    theme::text(
        ui,
        gettext(locale, "Name"),
        theme::medium(13.0),
        palette.secondary,
    );
    let field = text_field(
        ui,
        &palette,
        locale,
        "playlist-name",
        name,
        &gettext(locale, "My playlist"),
        true,
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        super::widgets::switch(ui, &palette, &gettext(locale, "Public playlist"), public);
        theme::text(
            ui,
            gettext(locale, "Public playlist"),
            theme::regular(14.0),
            palette.text,
        );
    });
    if !add_uris.is_empty() {
        ui.add_space(6.0);
        let count = add_uris.len();
        theme::text(
            ui,
            ngettext(
                locale,
                // Translators: {count} is the number of songs.
                "{count} song will be added.",
                "{count} songs will be added.",
                count as u32,
            )
            .replace("{count}", &count.to_string()),
            theme::regular(13.0),
            palette.secondary,
        );
    }
    ui.add_space(20.0);
    let submit = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    let name_value = name.trim().to_string();
    let public_value = *public;
    let uris = add_uris.clone();
    buttons(ui, |ui| {
        if busy {
            theme::spinner(ui, 18.0, palette.accent);
        } else {
            let create = theme::pill_button(ui, &palette, &gettext(locale, "Create"), true)
                .clicked()
                || submit;
            if create && !name_value.is_empty() {
                app.actions.push(Action::CreatePlaylist {
                    name: name_value.clone(),
                    public: public_value,
                    add_uris: uris.clone(),
                });
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        }
    });
}

fn edit_playlist(app: &mut App, ui: &mut egui::Ui) {
    let existing_image = if let Some(Dialog::EditPlaylist { id, .. }) = &app.dialog {
        app.library
            .playlists
            .get()
            .and_then(|playlists| playlists.iter().find(|playlist| &playlist.id == id))
            .and_then(|playlist| crate::api::models::pick_image(&playlist.images, 100))
            .map(str::to_owned)
    } else {
        None
    };
    let palette = app.palette;
    let locale = app.locale;
    let busy = app.playlist_busy;
    let Some(Dialog::EditPlaylist {
        cover,
        id,
        name,
        description,
        public,
    }) = &mut app.dialog
    else {
        return;
    };
    theme::text(
        ui,
        gettext(locale, "Edit details"),
        theme::bold(20.0),
        palette.text,
    );
    ui.add_space(12.0);
    // The fields scroll in the room the dialog's body has left above Save and
    // Cancel: the 20 points over them, their 32 and the spacing between.
    let below = 20.0 + 32.0 + 2.0 * ui.spacing().item_spacing.y + 4.0;
    let room = ui.clip_rect().bottom() - ui.cursor().top() - below;
    // All the fields take 300 points. In a window too short for them the
    // description starts as one line, so the last of them still shows.
    let description_rows = if room < 304.0 { 1 } else { 3 };
    egui::ScrollArea::vertical()
        .max_height(room.max(100.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(selected) = &cover.selection {
                    ui.ctx()
                        .include_bytes(selected.uri.clone(), selected.jpeg.clone());
                    ui.add(
                        egui::Image::new(selected.uri.clone())
                            .texture_options(crate::images::COVER_TEXTURE)
                            .fit_to_exact_size(egui::vec2(72.0, 72.0))
                            .alt_text(gettext(locale, "Selected playlist cover")),
                    );
                } else if let Some(url) = &existing_image {
                    ui.add(
                        egui::Image::new(url)
                            .texture_options(crate::images::COVER_TEXTURE)
                            .fit_to_exact_size(egui::vec2(72.0, 72.0))
                            .alt_text(gettext(locale, "Current playlist cover")),
                    );
                }
                ui.vertical(|ui| {
                    if cover.request.is_some() || cover.uploading.is_some() {
                        theme::spinner(ui, 18.0, palette.accent);
                        theme::text(
                            ui,
                            if cover.uploading.is_some() {
                                gettext(locale, "Uploading cover…")
                            } else {
                                gettext(locale, "Choosing cover…")
                            },
                            theme::regular(13.0),
                            palette.secondary,
                        );
                    } else {
                        if theme::pill_button(ui, &palette, &gettext(locale, "Change cover"), false)
                            .clicked()
                        {
                            app.actions.push(Action::ChoosePlaylistCover(id.clone()));
                        }
                        if cover.selection.is_some()
                            && theme::pill_button(
                                ui,
                                &palette,
                                &gettext(locale, "Upload cover"),
                                true,
                            )
                            .clicked()
                        {
                            app.actions.push(Action::UploadPlaylistCover(id.clone()));
                        }
                    }
                });
            });
            if let Some(error) = &cover.error {
                ui.add(egui::Label::new(egui::RichText::new(error).color(palette.text)).wrap());
            }
            ui.add_space(10.0);
            theme::text(
                ui,
                gettext(locale, "Name"),
                theme::medium(13.0),
                palette.secondary,
            );
            text_field(
                ui,
                &palette,
                locale,
                "edit-name",
                name,
                &gettext(locale, "Playlist name"),
                true,
            );
            ui.add_space(10.0);
            theme::text(
                ui,
                gettext(locale, "Description"),
                theme::medium(13.0),
                palette.secondary,
            );
            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    super::widgets::text_edit(
                        ui,
                        locale,
                        egui::TextEdit::multiline(description)
                            .id(egui::Id::unique("edit-description"))
                            .hint_text(
                                egui::RichText::new(gettext(locale, "Optional description"))
                                    .color(palette.dim),
                            )
                            .font(theme::regular(14.0))
                            .frame(egui::Frame::NONE)
                            .desired_rows(description_rows)
                            .desired_width(f32::INFINITY),
                    );
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                // Unknown shows as off; only a change of the switch is sent, so
                // a playlist nothing has described keeps whatever it was.
                let mut shown = public.unwrap_or(false);
                if super::widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "Public playlist"),
                    &mut shown,
                )
                .changed()
                {
                    *public = Some(shown);
                }
                theme::text(
                    ui,
                    gettext(locale, "Public playlist"),
                    theme::regular(14.0),
                    palette.text,
                );
            });
        });
    ui.add_space(20.0);
    let id = id.clone();
    let busy = busy || cover.uploading.is_some() || cover.request.is_some();
    let name_value = name.trim().to_string();
    let description_value = description.trim().to_string();
    let public_value = *public;
    buttons(ui, |ui| {
        if busy {
            theme::spinner(ui, 18.0, palette.accent);
        } else {
            if theme::pill_button(ui, &palette, &gettext(locale, "Save"), true).clicked()
                && !name_value.is_empty()
            {
                app.actions.push(Action::UpdatePlaylist {
                    id: id.clone(),
                    name: name_value.clone(),
                    description: description_value.clone(),
                    public: public_value,
                });
            }
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::duplicate_message;
    use crate::api::models::{PlayableItem, Track};
    use crate::i18n::Locale;

    fn song(uri: &str, name: &str) -> PlayableItem {
        PlayableItem::Track(Track {
            uri: uri.into(),
            name: name.into(),
            ..Default::default()
        })
    }

    #[test]
    fn duplicate_dialog_names_the_song() {
        let items = vec![song("spotify:track:honey", "Honey")];
        let message = duplicate_message(
            Locale::English,
            "The best music ever",
            &items,
            &["spotify:track:honey".into()],
        );

        assert_eq!(
            message,
            "“Honey” is already in “The best music ever”. Add it again?"
        );
    }

    #[test]
    fn duplicate_dialog_names_only_the_duplicates_in_a_selection() {
        let items = vec![
            song("spotify:track:honey", "Honey"),
            song("spotify:track:new", "New song"),
        ];
        let message = duplicate_message(
            Locale::English,
            "The best music ever",
            &items,
            &["spotify:track:honey".into()],
        );

        assert_eq!(
            message,
            "“Honey” is already in “The best music ever”. Add them anyway?"
        );
    }
}

/// How far the large cover has come in, 0 to 1 over a fifth of a second
/// from the frame it is first drawn.
fn cover_art_opened(ctx: &egui::Context, reduced: bool) -> f32 {
    let id = egui::Id::unique("cover-art-opened");
    let now = ctx.input(|input| input.time);
    let frame = ctx.cumulative_frame_nr();
    let since = ctx.data_mut(|data| {
        let (since, last) = data.get_temp::<(f64, u64)>(id).unwrap_or((now, frame));
        let since = if frame - last > 1 { now } else { since };
        data.insert_temp(id, (since, frame));
        since
    });
    let t = ((now - since) / 0.2) as f32;
    if reduced || t >= 1.0 {
        return 1.0;
    }
    ctx.request_repaint();
    super::EASE_OUT.ease(t)
}

/// A page's header cover, as large as the window allows, over the dimmed
/// page. A click anywhere, on the cover or around it, or Esc closes it.
fn cover_art(app: &mut App, ctx: &egui::Context, url: &str, shown: Option<&str>, title: &str) {
    let palette = app.palette;
    let side = cover_art_side(ctx.content_rect().size());
    let opened = cover_art_opened(ctx, app.motion.reduced());
    let response = egui::Modal::new(egui::Id::unique("cover-art"))
        .frame(Frame::new().shadow(egui::epaint::Shadow {
            offset: [0, 10],
            blur: 40,
            spread: 0,
            color: palette.shadow,
        }))
        .backdrop_color(
            egui::Color32::from_black_alpha(if palette.dark { 190 } else { 150 })
                .gamma_multiply(opened),
        )
        .show(ctx, |ui| {
            ui.set_opacity(opened);
            let (rect, cover) =
                ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::click());
            cover.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, title));
            super::widgets::paint_cover_with_thumbnail(
                ui,
                &palette,
                super::widgets::CoverSources {
                    requested: Some(url),
                    previous: shown,
                    ..Default::default()
                },
                egui::Rect::from_center_size(rect.center(), rect.size() * (0.96 + 0.04 * opened)),
                8.0,
                theme::Icon::Music,
                Some(app.backend.art()),
            );
            cover.clicked()
        });
    app.dialog_rect = Some(response.response.rect);
    if response.inner || response.should_close() {
        app.actions.push(Action::CloseDialog);
    }
}

/// The enlarged cover's side: as much of the window as leaves a margin
/// around it, and no larger than Spotify's largest artwork, 640 pixels wide.
fn cover_art_side(window: egui::Vec2) -> f32 {
    (window.x.min(window.y) - 96.0).clamp(120.0, 640.0)
}

#[cfg(test)]
mod cover_art_tests {
    use super::cover_art_side;

    #[test]
    fn the_enlarged_cover_fits_the_window_up_to_spotifys_largest_artwork() {
        assert_eq!(cover_art_side(egui::vec2(1240.0, 800.0)), 640.0);
        assert_eq!(cover_art_side(egui::vec2(760.0, 620.0)), 524.0);
        assert_eq!(cover_art_side(egui::vec2(100.0, 100.0)), 120.0);
    }
}

#[cfg(test)]
mod shortcuts_tests {
    use crate::app::{App, AppOptions};
    use crate::backend::Waker;
    use crate::model::Dialog;
    use crate::paths::AppDirs;
    use crate::settings::Settings;
    use crate::theme;

    /// The shortcuts list is taller than a laptop window, so it scrolls,
    /// and Done stays inside the dialog where it can be clicked.
    #[test]
    fn the_shortcuts_dialog_keeps_done_in_view_in_a_short_window() {
        for height in [800.0, 600.0, 480.0] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let root = std::env::temp_dir().join(format!(
                "rustispot-shortcuts-done-{}-{height}",
                std::process::id()
            ));
            let mut app = App::new(
                &Waker::default(),
                AppDirs {
                    config: root.join("config"),
                    state: root.join("state"),
                    cache: root.join("cache"),
                },
                Settings::default(),
                AppOptions {
                    media_controls: false,
                    restore_sign_in: false,
                    tray: false,
                    autostart: false,
                },
            );
            app.dialog = Some(Dialog::Shortcuts);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, height));
            let mut tree = None;
            // Let the dialog fade in and settle on its measured height.
            for _ in 0..40 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    },
                    |ui| super::show(&mut app, ui.ctx()),
                );
                output.textures_delta.clear();
                tree = output.platform_output.accesskit_update;
            }
            let tree = tree.expect("an accessibility tree");
            let done = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some("Done") && node.role() == egui::accesskit::Role::Button
                })
                .expect("the Done button")
                .1
                .bounds()
                .unwrap();
            let surface = app.dialog_rect.expect("the dialog's surface");
            assert!(
                done.y0 >= f64::from(surface.top()) && done.y1 <= f64::from(surface.bottom()),
                "Done at {done:?} lies outside the dialog {surface:?} in a window {height} tall"
            );
            assert!(
                done.y1 <= f64::from(height),
                "Done at {done:?} lies below a window {height} tall"
            );
        }
    }
}
