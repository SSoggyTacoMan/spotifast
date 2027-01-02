//! Packaging icons must load in Qt's SVG renderer (system tray / desktop).
use std::fs;
use std::path::PathBuf;

#[test]
fn linux_tray_svg_avoids_filters_qt_rejects() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packaging/icons/rustispot.svg");
    let svg = fs::read_to_string(&path).expect("rustispot.svg");
    assert!(
        !svg.contains("feFuncA") && !svg.contains("<filter"),
        "Qt 6 rejects feFuncA inside feComponentTransfer; the tray then shows a checkerboard (#660)"
    );
    assert!(svg.contains("viewBox"), "icon must remain a valid SVG mark");
}

/// The site's logo and the Linux icon are one drawing.
#[test]
fn the_site_shows_the_packaged_icon() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| fs::read_to_string(root.join(path)).expect(path);
    assert_eq!(
        read("docs/assets/images/logo.svg"),
        read("packaging/icons/rustispot.svg")
    );
}

/// The Mac icon ships with every size macOS asks for, so none is shrunk
/// from a larger one. An `.icns` is a list of blocks, each a four-letter
/// type and a length.
#[test]
fn the_mac_icon_has_every_size() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packaging/macos/rustispot.icns");
    let icns = fs::read(&path).expect("rustispot.icns");
    assert_eq!(&icns[..4], b"icns");
    let mut kinds = Vec::new();
    let mut at = 8;
    while at + 8 <= icns.len() {
        let length = u32::from_be_bytes(icns[at + 4..at + 8].try_into().unwrap()) as usize;
        assert!(length >= 8, "a broken block at {at}");
        kinds.push(String::from_utf8_lossy(&icns[at..at + 4]).into_owned());
        at += length;
    }
    for kind in [
        "ic12", "ic07", "ic13", "ic08", "ic04", "ic14", "ic09", "ic05", "ic10", "ic11",
    ] {
        assert!(
            kinds.iter().any(|have| have == kind),
            "no {kind} in {kinds:?}"
        );
    }
}
