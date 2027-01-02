#[cfg(target_os = "macos")]
pub(crate) use crate::mac_status::Tray;
#[cfg(not(target_os = "macos"))]
pub(crate) use fastframe_tray::Tray;

#[cfg(any(target_os = "macos", test))]
pub(crate) fn mini_frame(id: &str) -> Option<[f64; 4]> {
    Some(match id {
        "view-now-playing" => [18., 134., 56., 56.],
        "now-title" => [86., 164., 190., 21.],
        "now-artist" => [86., 142., 190., 18.],
        "save" => [278., 144., 36., 36.],
        "shuffle" => [12., 50., 42., 42.],
        "previous" => [76., 49., 56., 44.],
        "play-pause" => [136., 49., 60., 44.],
        "next" => [200., 49., 56., 44.],
        "repeat" => [278., 50., 42., 42.],
        "view-lyrics" => [53., 8., 106., 32.],
        "view-queue" => [173., 8., 106., 32.],
        _ => return None,
    })
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn mini_label<'a>(id: &str, label: &'a str) -> &'a str {
    match id {
        "now-title" if label.is_empty() => "Nothing playing",
        _ => label,
    }
}

/// What VoiceOver and Voice Control call the control: its visible words where
/// those differ from the menu's.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn spoken_label<'a>(id: &str, label: &'a str) -> &'a str {
    match id {
        "view-queue" => "Up Next",
        _ => label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mini_player_controls_stay_within_the_native_card() {
        let mut frames: Vec<(&str, [f64; 4])> = Vec::new();
        for id in [
            "shuffle",
            "repeat",
            "save",
            "view-lyrics",
            "view-queue",
            "now-title",
            "now-artist",
            "previous",
            "play-pause",
            "next",
            "view-now-playing",
        ] {
            let [x, y, width, height] = mini_frame(id).expect("native card control");
            for &(other, [left, bottom, w, h]) in &frames {
                assert!(
                    x + width <= left || left + w <= x || y + height <= bottom || bottom + h <= y,
                    "{id} overlaps {other}"
                );
            }
            frames.push((id, [x, y, width, height]));
            assert!(x >= 12.0 && y >= 6.0);
            assert!(x + width <= 320.0 && y + height <= 196.0);
        }
        assert!(mini_frame("quit").is_none());
        assert!(mini_frame("check-for-updates").is_none());
    }

    #[test]
    fn mini_player_names_empty_playback() {
        assert_eq!(mini_label("now-title", ""), "Nothing playing");
        assert_eq!(mini_label("now-title", "Rosewood"), "Rosewood");
        assert_eq!(spoken_label("view-queue", "Queue"), "Up Next");
        assert_eq!(spoken_label("shuffle", "Shuffle: On"), "Shuffle: On");
        assert!(mini_frame("more").is_none());
        let [x, _, w, _] = mini_frame("play-pause").unwrap();
        assert_eq!(x + w / 2., 166.);
    }
}
