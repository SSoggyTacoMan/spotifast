//! Bringing palette files into the themes folder and writing one out, so a
//! theme can be passed on without opening that folder.
//!
//! A file from somebody else is untrusted: its size is checked before it is
//! read, its name is cleaned, it never replaces a theme that is there, and it
//! is written in one step. Nothing here runs on the UI thread except
//! [`exportable`] and [`reserved_names`], which touch no files.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use fastframe_theme::{MAX_DIRECTORY_ENTRIES, MAX_FILE_BYTES, MAX_THEMES};

use crate::settings::{Settings, ThemeChoice};
use crate::theme::{Catalog, CustomTheme, Palette};

/// The longest a theme's name is kept, in bytes, with room left for a
/// number, `.json` and the temporary name it is written under.
const MAX_NAME_BYTES: usize = 100;

/// Why a file was not brought into the themes folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unreadable,
    TooLarge,
    NotJson,
    NotATheme,
    /// A colour of this name is unknown, or its value is not a colour.
    BadColor(String),
    NoColors,
    FolderFull,
    NotSaved,
}

/// What an import did: the themes now in the folder, and the files left out,
/// each by the name it was chosen under.
#[derive(Clone, Debug, Default)]
pub struct Import {
    pub added: Vec<CustomTheme>,
    pub refused: Vec<(String, Refusal)>,
}

/// Copies each usable file of `files` into `folder` under a free name.
/// `reserved` holds the filenames the app lists or has saved, which a new
/// theme must not take even when no file of that name is there.
pub fn import(folder: &Path, files: &[PathBuf], reserved: &[String]) -> Import {
    let mut import = Import::default();
    let created = std::fs::create_dir_all(folder);
    let mut held = Held::read(folder, reserved);
    for file in files {
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let added = read_capped(file).and_then(|bytes| {
            let palette = check(&bytes)?;
            if let Err(error) = &created {
                log::warn!("unable to create the themes folder: {error}");
                return Err(Refusal::NotSaved);
            }
            if held.full() {
                return Err(Refusal::FolderFull);
            }
            let filename = held.save(folder, &safe_stem(&name), &bytes)?;
            Ok(CustomTheme { filename, palette })
        });
        match added {
            Ok(theme) => import.added.push(theme),
            Err(refusal) => {
                log::warn!("unable to import theme {name:?}: {refusal:?}");
                import.refused.push((name, refusal));
            }
        }
    }
    import
}

/// What the themes folder holds already.
struct Held {
    /// Names that are taken, in lower case: macOS and Windows tell two names
    /// apart only by more than their case.
    taken: HashSet<String>,
    entries: usize,
    themes: usize,
}

impl Held {
    fn read(folder: &Path, reserved: &[String]) -> Self {
        let mut held = Self {
            taken: reserved.iter().map(|name| name.to_lowercase()).collect(),
            entries: 0,
            themes: 0,
        };
        // The live desktop palette's name, followed or not.
        held.taken
            .insert(fastframe_theme::omarchy::FILENAME.to_owned());
        let Ok(entries) = std::fs::read_dir(folder) else {
            return held;
        };
        for entry in entries.take(MAX_DIRECTORY_ENTRIES + 1).flatten() {
            held.entries += 1;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if name.ends_with(".json") && !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                held.themes += 1;
            }
            held.taken.insert(name.to_lowercase());
        }
        held
    }

    /// Whether one more file would be more than the catalogue lists.
    fn full(&self) -> bool {
        self.themes >= MAX_THEMES || self.entries >= MAX_DIRECTORY_ENTRIES
    }

    /// Writes `bytes` as `stem.json`, or `stem 2.json` and so on when that
    /// name is taken, and returns the name used.
    fn save(&mut self, folder: &Path, stem: &str, bytes: &[u8]) -> Result<String, Refusal> {
        for number in 1..=1000 {
            let filename = if number == 1 {
                format!("{stem}.json")
            } else {
                format!("{stem} {number}.json")
            };
            if self.taken.contains(&filename.to_lowercase()) {
                continue;
            }
            let path = folder.join(&filename);
            // Claims the name: this fails for anything already there, a
            // link included, so nothing is ever replaced or followed.
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map(drop)
            {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    log::warn!("unable to create theme {filename:?}: {error}");
                    return Err(Refusal::NotSaved);
                }
            }
            if let Err(error) = fastframe_file::write(&path, bytes) {
                log::warn!("unable to write theme {filename:?}: {error}");
                let _ = std::fs::remove_file(&path);
                return Err(Refusal::NotSaved);
            }
            self.taken.insert(filename.to_lowercase());
            self.entries += 1;
            self.themes += 1;
            return Ok(filename);
        }
        Err(Refusal::NotSaved)
    }
}

/// A file's bytes, up to the most a theme may be.
fn read_capped(path: &Path) -> Result<Vec<u8>, Refusal> {
    // Looked at before it is opened: a pipe or a device would never end.
    let metadata = std::fs::metadata(path).map_err(|_| Refusal::Unreadable)?;
    if !metadata.is_file() {
        return Err(Refusal::Unreadable);
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(Refusal::TooLarge);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| Refusal::Unreadable)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(Refusal::TooLarge);
    }
    Ok(bytes)
}

/// The palette in `bytes`, accepted by the parser the themes folder uses.
fn check(bytes: &[u8]) -> Result<Palette, Refusal> {
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| Refusal::NotJson)?;
    let colors = value.get("colors").and_then(serde_json::Value::as_object);
    // Looked through first, to name the colour at fault.
    let mut scratch = Palette::dark();
    for (name, color) in colors.into_iter().flatten() {
        let usable = color
            .as_str()
            .and_then(fastframe_theme::parse_color)
            .is_some_and(|color| fastframe_theme::Palette::set(&mut scratch, name, color));
        if !usable {
            let name = name.chars().filter(|c| !c.is_control()).take(32).collect();
            return Err(Refusal::BadColor(name));
        }
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::NotJson)?;
    let palette =
        fastframe_theme::parse_palette::<Palette>(text).map_err(|_| Refusal::NotATheme)?;
    if colors.is_none_or(serde_json::Map::is_empty) {
        return Err(Refusal::NoColors);
    }
    Ok(palette)
}

/// A file's name without `.json`, made safe to use in the themes folder on
/// every system: one name and never a path, not hidden, and none of the
/// names Windows keeps for itself.
fn safe_stem(file_name: &str) -> String {
    let stem = file_name
        .len()
        .checked_sub(".json".len())
        .filter(|&at| {
            file_name
                .get(at..)
                .is_some_and(|end| end.eq_ignore_ascii_case(".json"))
        })
        .and_then(|at| file_name.get(..at))
        .unwrap_or(file_name);
    let cleaned: String = stem
        .chars()
        // Direction marks could make the name read as something else.
        .filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .map(|c| match c {
            '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let mut name = cleaned
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .to_owned();
    let mut end = name.len().min(MAX_NAME_BYTES);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name.truncate(end);
    let name = name.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if name.is_empty() {
        "theme".to_owned()
    } else if is_device_name(name) {
        format!("theme {name}")
    } else {
        name.to_owned()
    }
}

/// Whether Windows reads `name` as a device, whatever follows its first dot.
fn is_device_name(name: &str) -> bool {
    let first = name.split('.').next().unwrap_or_default();
    let first = first.trim_end().to_ascii_uppercase();
    if matches!(
        first.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let mut rest = match first
        .strip_prefix("COM")
        .or_else(|| first.strip_prefix("LPT"))
    {
        Some(rest) => rest.chars(),
        None => return false,
    };
    matches!(rest.next(), Some('0'..='9' | '¹' | '²' | '³')) && rest.next().is_none()
}

/// The filenames a new theme must leave alone, listed or saved.
pub fn reserved_names(settings: &Settings, catalog: &Catalog) -> Vec<String> {
    catalog
        .themes()
        .iter()
        .map(|theme| theme.filename.clone())
        .chain(settings.custom_theme.clone())
        .chain(settings.theme_pair.filenames())
        .collect()
}

/// The chosen theme, as it can be written out.
#[derive(Clone, Debug, PartialEq)]
pub struct Export {
    /// Its file in the themes folder, if it has one.
    pub filename: Option<String>,
    /// The name the save dialog starts with.
    pub suggested: String,
    pub palette: Palette,
}

/// Why there is no one theme to write out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unexportable {
    /// Follow system shows a light look or a dark one, not one theme.
    FollowsSystem,
    /// The chosen file has no colours to show.
    Unavailable,
}

/// The theme chosen in the picker.
pub fn exportable(settings: &Settings, catalog: &Catalog) -> Result<Export, Unexportable> {
    let file = |filename: &str, palette| Export {
        filename: Some(filename.to_owned()),
        suggested: format!(
            "{}.json",
            safe_stem(fastframe_theme::display_name(filename))
        ),
        palette,
    };
    let built_in = |suggested: &str, palette| Export {
        filename: None,
        suggested: suggested.to_owned(),
        palette,
    };
    if let Some(filename) = &settings.custom_theme {
        return settings
            .custom_theme_cache
            .as_ref()
            .filter(|theme| &theme.filename == filename)
            .or_else(|| catalog.find(filename))
            .map(|theme| file(filename, theme.palette))
            .ok_or(Unexportable::Unavailable);
    }
    match settings.theme {
        ThemeChoice::Dark => Ok(built_in("RustiSpot Dark.json", Palette::dark())),
        ThemeChoice::Light => Ok(built_in("RustiSpot Light.json", Palette::light())),
        // Following Omarchy is one palette, whatever the system says.
        ThemeChoice::System => settings
            .system_theme_cache
            .as_ref()
            .map(|theme| file(&theme.filename, theme.palette))
            .ok_or(Unexportable::FollowsSystem),
    }
}

/// `palette` as a palette file that names every colour.
fn palette_json(palette: &Palette) -> String {
    // Taken apart in full, so a new colour cannot be left out here.
    let Palette {
        dark,
        window,
        panel,
        surface,
        surface_hover,
        surface_active,
        outline,
        text,
        secondary,
        dim,
        accent,
        accent_hover,
        on_accent,
        danger,
        warning,
        overlay,
        shadow,
        tint,
    } = *palette;
    let colors = [
        ("window", window),
        ("panel", panel),
        ("surface", surface),
        ("surface_hover", surface_hover),
        ("surface_active", surface_active),
        ("outline", outline),
        ("text", text),
        ("secondary", secondary),
        ("dim", dim),
        ("accent", accent),
        ("accent_hover", accent_hover),
        ("on_accent", on_accent),
        ("danger", danger),
        ("warning", warning),
        ("overlay", overlay),
        ("shadow", shadow),
        ("tint", tint),
    ]
    .map(|(name, color)| {
        let [r, g, b, a] = color.to_srgba_unmultiplied();
        if a == u8::MAX {
            format!("    \"{name}\": \"#{r:02x}{g:02x}{b:02x}\"")
        } else {
            format!("    \"{name}\": \"#{r:02x}{g:02x}{b:02x}{a:02x}\"")
        }
    })
    .join(",\n");
    let base = if dark { "dark" } else { "light" };
    format!("{{\n  \"base\": \"{base}\",\n  \"colors\": {{\n{colors}\n  }}\n}}\n")
}

/// Writes a theme to `destination`: its own file in `folder` as it is, or
/// its colours written out where it has no file there. A link in the themes
/// folder is not followed.
pub fn export(
    folder: &Path,
    filename: Option<&str>,
    palette: &Palette,
    destination: &Path,
) -> Result<(), String> {
    let own = filename
        .filter(|name| Path::new(name).file_name() == Some(OsStr::new(name)))
        .map(|name| folder.join(name))
        .filter(|path| std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file()))
        .and_then(|path| read_capped(&path).ok())
        .filter(|bytes| check(bytes).is_ok());
    let bytes = match own {
        Some(bytes) => bytes,
        None => {
            let text = palette_json(palette);
            if check(text.as_bytes()).as_ref() != Ok(palette) {
                return Err("the palette cannot be written out exactly".to_owned());
            }
            text.into_bytes()
        }
    };
    fastframe_file::write(destination, bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    /// An empty folder of this test's own, removed when it ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "rustispot-theme-share-{name}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn file(&self, name: &str, contents: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, contents).unwrap();
            path
        }

        fn themes(&self) -> PathBuf {
            self.0.join("themes")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const NORD: &str = r##"{"base":"dark","colors":{"accent":"#88c0d0"}}"##;

    fn names(import: &Import) -> Vec<&str> {
        import
            .added
            .iter()
            .map(|theme| theme.filename.as_str())
            .collect()
    }

    #[test]
    fn an_exported_theme_imports_again_unchanged() {
        let scratch = Scratch::new("round-trip");
        let mut translucent = Palette::light();
        translucent.tint = Color32::from_rgba_unmultiplied(10, 200, 30, 24);
        translucent.shadow = Color32::from_black_alpha(1);
        translucent.overlay = Color32::from_rgba_unmultiplied(250, 3, 128, 201);
        for (number, palette) in [Palette::dark(), Palette::light(), translucent]
            .into_iter()
            .enumerate()
        {
            let saved = scratch.0.join(format!("out {number}.json"));
            export(&scratch.themes(), None, &palette, &saved).unwrap();
            let import = import(&scratch.themes(), &[saved], &[]);
            assert!(import.refused.is_empty(), "{:?}", import.refused);
            assert_eq!(import.added[0].palette, palette);
        }
    }

    #[test]
    fn a_theme_with_a_file_is_exported_as_that_file() {
        let scratch = Scratch::new("own-file");
        std::fs::create_dir_all(scratch.themes()).unwrap();
        std::fs::write(scratch.themes().join("Nord.json"), NORD).unwrap();
        let saved = scratch.0.join("saved.json");
        let palette = check(NORD.as_bytes()).unwrap();
        export(&scratch.themes(), Some("Nord.json"), &palette, &saved).unwrap();
        assert_eq!(std::fs::read_to_string(&saved).unwrap(), NORD);
    }

    #[cfg(unix)]
    #[test]
    fn export_does_not_follow_a_link_out_of_the_themes_folder() {
        let scratch = Scratch::new("link");
        std::fs::create_dir_all(scratch.themes()).unwrap();
        let outside = scratch.file("outside.json", r##"{"colors":{"accent":"#ff0000"}}"##);
        std::os::unix::fs::symlink(&outside, scratch.themes().join("linked.json")).unwrap();
        let saved = scratch.0.join("saved.json");
        let shown = Palette::light();
        export(&scratch.themes(), Some("linked.json"), &shown, &saved).unwrap();
        assert_eq!(check(&std::fs::read(saved).unwrap()).unwrap(), shown);
    }

    #[test]
    fn a_taken_name_gets_a_number_and_nothing_is_replaced() {
        let scratch = Scratch::new("clash");
        std::fs::create_dir_all(scratch.themes()).unwrap();
        std::fs::write(scratch.themes().join("nord.json"), "mine").unwrap();
        let chosen = scratch.file("Nord.json", NORD);
        let first = import(&scratch.themes(), std::slice::from_ref(&chosen), &[]);
        assert_eq!(names(&first), ["Nord 2.json"]);
        // A saved or listed name is left alone with no file of that name.
        let second = import(&scratch.themes(), &[chosen], &["Nord 3.json".to_owned()]);
        assert_eq!(names(&second), ["Nord 4.json"]);
        assert_eq!(
            std::fs::read_to_string(scratch.themes().join("nord.json")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn each_unusable_file_says_what_is_wrong() {
        let scratch = Scratch::new("bad");
        let large = format!(
            r##"{{"colors":{{"accent":"#88c0d0"}}}}{}"##,
            " ".repeat(MAX_FILE_BYTES as usize)
        );
        let files = [
            scratch.file("words.json", "not json"),
            scratch.file("list.json", "[1]"),
            scratch.file("typo.json", r##"{"colors":{"acent":"#88c0d0"}}"##),
            scratch.file("short.json", r##"{"colors":{"text":"#fff"}}"##),
            scratch.file("empty.json", r#"{"base":"light"}"#),
            scratch.file("large.json", &large),
            scratch.0.join("missing.json"),
            scratch.file("fine.json", NORD),
        ];
        let import = import(&scratch.themes(), &files, &[]);
        assert_eq!(names(&import), ["fine.json"]);
        let refused: Vec<&Refusal> = import.refused.iter().map(|(_, why)| why).collect();
        assert_eq!(
            refused,
            [
                &Refusal::NotJson,
                &Refusal::NotATheme,
                &Refusal::BadColor("acent".to_owned()),
                &Refusal::BadColor("text".to_owned()),
                &Refusal::NoColors,
                &Refusal::TooLarge,
                &Refusal::Unreadable,
            ]
        );
        assert_eq!(std::fs::read_dir(scratch.themes()).unwrap().count(), 1);
    }

    #[test]
    fn no_more_themes_than_the_catalogue_lists() {
        let scratch = Scratch::new("full");
        std::fs::create_dir_all(scratch.themes()).unwrap();
        for number in 0..MAX_THEMES - 1 {
            std::fs::write(scratch.themes().join(format!("{number}.json")), NORD).unwrap();
        }
        let files = [
            scratch.file("last.json", NORD),
            scratch.file("one too many.json", NORD),
        ];
        let import = import(&scratch.themes(), &files, &[]);
        assert_eq!(names(&import), ["last.json"]);
        assert_eq!(
            import.refused,
            [("one too many.json".to_owned(), Refusal::FolderFull)]
        );
    }

    #[test]
    fn hostile_names_become_one_plain_file_name() {
        for (name, expected) in [
            ("../../etc/passwd", "-..-etc-passwd"),
            ("..\\..\\boot.json", "-..-boot"),
            (".hidden.JSON", "hidden"),
            (" .. ", "theme"),
            (".json", "theme"),
            ("CON.json", "theme CON"),
            ("lpt1.backup.json", "theme lpt1.backup"),
            ("com¹", "theme com¹"),
            ("Console.json", "Console"),
            ("a:b*c?.json", "a-b-c-"),
            ("trailing. . .json", "trailing"),
            ("\u{202e}nosj.json", "nosj"),
            ("line\nbreak.json", "line-break"),
        ] {
            assert_eq!(safe_stem(name), expected, "{name:?}");
        }
        assert!(safe_stem(&"é".repeat(200)).len() <= MAX_NAME_BYTES);
    }

    #[test]
    fn the_chosen_theme_decides_what_export_offers() {
        let catalog = Catalog::preview(Vec::new(), false);
        let mut settings = Settings::default();
        assert_eq!(
            exportable(&settings, &catalog),
            Err(Unexportable::FollowsSystem)
        );
        settings.theme = ThemeChoice::Light;
        let light = exportable(&settings, &catalog).unwrap();
        assert_eq!(light.suggested, "RustiSpot Light.json");
        assert_eq!(light.palette, Palette::light());
        settings.custom_theme = Some("Nord.json".to_owned());
        assert_eq!(
            exportable(&settings, &catalog),
            Err(Unexportable::Unavailable)
        );
        settings.custom_theme_cache = Some(CustomTheme {
            filename: "Nord.json".to_owned(),
            palette: Palette::dark(),
        });
        let nord = exportable(&settings, &catalog).unwrap();
        assert_eq!(nord.filename.as_deref(), Some("Nord.json"));
        assert_eq!(nord.suggested, "Nord.json");
    }
}
