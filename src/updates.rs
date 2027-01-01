//! Self-update from GitHub releases, through fastframe-update.
//!
//! The previous release's helper installs the first release built on the
//! crate, so what it relies on stays the same: `--version` prints
//! `<command> <version>`, the new app accepts `--update-receipt` and
//! `--update-error` (stripped by [`fastframe_update::intercept`] before the
//! argument parser), and the handoff and receipt files keep their format.
//!
//! A managed copy links to the verified fork release. The fork has no
//! distribution feeds of its own. Only a Flatpak bundle gets a local
//! installation command, paired with the exact release asset.
//!
//! A copy that can replace itself updates on its own, by fastframe-update's
//! shared rules ([`policy`]): a newer release on the same major version
//! downloads in the background (not on a metered connection or without
//! internet) and installs at the next start, before the window opens,
//! unless the person turned **Update automatically** off or went back to an
//! older version on purpose. Restart to update still installs it at once.

pub use fastframe_update::policy::{self, Offer};
pub use fastframe_update::{
    CHECK_INTERVAL, DownloadState, Installation, Kind, Manager, Prepared, Release, Source,
    Unsupported, Updater,
};
use fastframe_update::{MacConfig, ReqwestTransport, UpdateConfig};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The version this build is.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where the release files are: this fork's releases, not upstream's, so a
/// fork build never replaces itself with an upstream release.
const DOWNLOADS: &str = "https://github.com/SSoggyTacoMan/rustispot/releases/download";

type UpdaterCache = Mutex<Option<(crate::settings::ProxyConfig, Updater)>>;
static UPDATER: UpdaterCache = Mutex::new(None);

pub const CONFIG: UpdateConfig = UpdateConfig {
    macos: MacConfig {
        bundle_ids: &[crate::APP_ID],
        executable_names: &[crate::APP_NAME],
        legacy_bundle_names: &[],
    },
    // Releases publish an Ed25519 signature for checksums.txt. Require it
    // before downloading an update, using the release workflow's public key.
    publisher_key: Some(include_str!("../assets/update-public-key.hex")),
    // Releases build their AppImages before publishing, so the signed
    // checksums.txt lists them (#737): an AppImage replaces itself with the
    // next one.
    appimage: true,
    ..UpdateConfig::new(
        "SSoggyTacoMan/rustispot",
        crate::APP_NAME,
        "rustispot",
        env!("CARGO_PKG_VERSION"),
    )
};

/// An updater on RustiSpot's HTTP client, through the configured proxy.
pub fn updater(proxy: &crate::settings::ProxyConfig) -> anyhow::Result<Updater> {
    cached_updater(&UPDATER, proxy, || {
        let builder = crate::http::blocking_builder(proxy).map_err(anyhow::Error::msg)?;
        Ok(Updater::new(CONFIG, ReqwestTransport::new(builder)?))
    })
}

/// Rebuilds the updater on its next use after proxy settings are reapplied.
pub fn forget_updater() {
    forget_cached_updater(&UPDATER);
}

fn forget_cached_updater(cache: &UpdaterCache) {
    *cache.lock().unwrap_or_else(|lock| lock.into_inner()) = None;
}

// Check, download, and handoff share the HTTP runtime, certificate store,
// and connection pool. A changed proxy policy discards the previous client;
// a failed replacement must never fall back to that client's route.
fn cached_updater(
    cache: &UpdaterCache,
    proxy: &crate::settings::ProxyConfig,
    create: impl FnOnce() -> anyhow::Result<Updater>,
) -> anyhow::Result<Updater> {
    let mut cached = cache.lock().unwrap_or_else(|lock| lock.into_inner());
    if let Some((policy, updater)) = cached.as_ref()
        && policy == proxy
    {
        return Ok(updater.clone());
    }
    *cached = None;
    let updater = create()?;
    *cached = Some((proxy.clone(), updater.clone()));
    Ok(updater)
}

/// How `release` reaches a copy that can install it: on its own
/// ([`Offer::Automatic`]) or when the person asks. `newest_run` is the
/// newest version that ran here ([`Settings::newest_run`](crate::settings::Settings::newest_run)).
pub fn offer(release: &str, automatic: bool, newest_run: Option<&str>) -> Offer {
    policy::offer(VERSION, release, automatic, Ok(()), newest_run)
}

/// Written into a download's staging folder, naming where it came from.
/// Upstream's builds stage into folders of the same name and sign with the
/// key this fork still trusts, so nothing else tells the two apart.
const SOURCE_MARKER: &str = "repository";
/// fastframe-update's record of a download, and of a handoff.
const STAGED: &str = "staged.json";
const HANDOFF: &str = "handoff.json";

/// [`Updater::download`], marking the download as this fork's so a later
/// start may install it.
pub fn download(
    updater: &Updater,
    release: &Release,
    progress: impl FnMut(u64, u64),
) -> anyhow::Result<Prepared> {
    let parent = updater
        .installation()
        .ok()
        .and_then(|installation| staging_parent(&installation));
    // A folder the updater could not clear away is not this download's.
    let before = parent.as_deref().map(kept_downloads);
    let prepared = updater.download(release, progress)?;
    match (parent, before) {
        (Some(parent), Some(Ok(before))) => mark_downloads(&parent, &before),
        _ => log::warn!("the download will not be kept for the next start"),
    }
    Ok(prepared)
}

/// The folder fastframe-update stages downloads in: beside what it replaces.
fn staging_parent(installation: &Installation) -> Option<PathBuf> {
    let root = match installation.kind {
        // The bundle, from `<bundle>/Contents/MacOS/<executable>`.
        Kind::MacBundle => installation.executable.ancestors().nth(3)?,
        _ => &installation.executable,
    };
    root.parent().map(Path::to_path_buf)
}

/// The staging folders in `parent` holding a download no helper has taken.
fn kept_downloads(parent: &Path) -> std::io::Result<Vec<PathBuf>> {
    let prefix = format!(".{}-update-", CONFIG.slug);
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(parent)? {
        let entry = entry?;
        let folder = entry.path();
        if entry.file_name().to_string_lossy().starts_with(&prefix)
            && folder.join(STAGED).is_file()
            && !folder.join(HANDOFF).exists()
        {
            folders.push(folder);
        }
    }
    Ok(folders)
}

/// Marks the downloads that were not there `before` this one.
fn mark_downloads(parent: &Path, before: &[PathBuf]) {
    let marked = kept_downloads(parent).and_then(|folders| {
        folders
            .iter()
            .filter(|folder| !before.contains(folder))
            .try_for_each(|folder| std::fs::write(folder.join(SOURCE_MARKER), CONFIG.repository))
    });
    if let Err(error) = marked {
        log::warn!("the download will not be kept for the next start: {error}");
    }
}

/// Whether the record in `folder` is for `installation`. The updater hands
/// off no other, and another copy's record beside this one is its own.
fn is_for(folder: &Path, installation: &Installation) -> std::io::Result<bool> {
    #[derive(serde::Deserialize)]
    struct Record {
        installation: Installation,
    }
    let record = std::fs::read(folder.join(STAGED))?;
    Ok(serde_json::from_slice::<Record>(&record)
        .is_ok_and(|record| record.installation == *installation))
}

/// Drops the record of every kept download for `installation` that this fork
/// did not make, so it is never handed to the helper; the next download
/// removes its folder.
fn reject_foreign_downloads(parent: &Path, installation: &Installation) -> std::io::Result<()> {
    for folder in kept_downloads(parent)? {
        if !is_for(&folder, installation)?
            || std::fs::read_to_string(folder.join(SOURCE_MARKER))
                .is_ok_and(|source| source == CONFIG.repository)
        {
            continue;
        }
        log::info!("ignoring an update this fork did not download");
        std::fs::remove_file(folder.join(STAGED))?;
    }
    Ok(())
}

/// At a start, before anything opens: hands the update an earlier run
/// downloaded to the helper when it installs on its own. `true` when the
/// helper took it and this process must quit now; it relaunches RustiSpot
/// with `arguments` once the new version is in place.
pub fn install_kept(automatic: bool, newest_run: Option<&str>, arguments: Vec<String>) -> bool {
    let updater = Updater::new(CONFIG, NoNetwork);
    if let Ok(installation) = updater.installation()
        && let Some(parent) = staging_parent(&installation)
        && let Err(error) = reject_foreign_downloads(&parent, &installation)
    {
        log::warn!("not installing a downloaded update at this start: {error}");
        return false;
    }
    let prepared = match updater.kept() {
        Ok(Some(prepared)) => prepared,
        Ok(None) => return false,
        Err(error) => {
            log::warn!("the update downloaded earlier failed its checks: {error:#}");
            return false;
        }
    };
    let version = prepared.version().to_owned();
    if !policy::installs_at_start(VERSION, &version, automatic, newest_run, true) {
        log::info!("keeping the downloaded update {version} for when it is asked for");
        return false;
    }
    log::info!("installing the update {version} downloaded earlier");
    match updater.handoff(prepared, arguments) {
        Ok(()) => true,
        Err(error) => {
            log::warn!("could not install the update {version} at start: {error:#}");
            false
        }
    }
}

/// A transport for work that never reaches the network: a kept download
/// and its handoff are checked against what was stored beside the app.
struct NoNetwork;

impl fastframe_update::Transport for NoNetwork {
    fn get(&self, _: &fastframe_update::Request<'_>) -> anyhow::Result<fastframe_update::Response> {
        anyhow::bail!("installing at start reads nothing from the network")
    }
}

/// Whether this copy can install the release it was checked against, or
/// what it says instead.
pub type Support = Result<Installation, Notice>;

/// What the update window says for a copy that can't install a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// Why, in fastframe-update's English sentence, or the error that kept
    /// the app from finding out. Shown when there is no [`Route`].
    pub reason: String,
    /// Whether something else installed this copy, such as Homebrew or a
    /// system package, so the window says where updates come from instead of
    /// naming a package manager that has no RustiSpot to fetch.
    pub managed: bool,
    /// How this copy gets the release instead, when the computer tells.
    pub route: Option<Route>,
}

impl Notice {
    /// A failure to find out whether this copy can update itself.
    pub fn failed(error: impl Into<String>) -> Self {
        Self {
            reason: error.into(),
            managed: false,
            route: None,
        }
    }
}

/// A fork Flatpak bundle and the command to install the downloaded file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub download: String,
    pub command: String,
}

/// Whether this copy can install `release`. Only a release whose
/// `checksums.txt` verifies with the key compiled in, and lists a download
/// of that version for this computer, is announced at all: a failure here
/// is the check's failure.
pub fn support(updater: &Updater, release: &Release) -> anyhow::Result<Support> {
    let verified = updater.verify(release)?;
    Ok(updater
        .installable(&verified)
        .map_err(|reason| notice(updater, &reason, &release.version)))
}

/// The notice for a copy that can't install `version`, for `reason`.
pub fn notice(updater: &Updater, reason: &Unsupported, version: &str) -> Notice {
    log::info!("update {version} available; this copy can't install it: {reason:?}");
    let managed = updater.managed_update().map(|update| update.manager);
    let user = directories::UserDirs::new();
    let saved = |name: &str| {
        let home = user.as_ref().map(directories::UserDirs::home_dir);
        match user.as_ref().and_then(directories::UserDirs::download_dir) {
            Some(folder) => shell_path(&folder.join(name), home),
            None => format!("~/Downloads/{name}"),
        }
    };
    Notice {
        reason: reason.to_string(),
        managed: managed.is_some(),
        route: route(managed, version, std::env::consts::ARCH, saved),
    }
}

/// A package name alone cannot identify a fork feed. Until the fork has
/// its own repositories, direct other managed installations to GitHub.
fn route(
    manager: Option<Manager>,
    version: &str,
    arch: &str,
    saved: impl FnOnce(&str) -> String,
) -> Option<Route> {
    if manager != Some(Manager::Flatpak)
        || !plain_version(version)
        || !matches!(arch, "x86_64" | "aarch64")
    {
        return None;
    }
    let name = format!("rustispot-v{version}-{arch}.flatpak");
    Some(Route {
        command: format!("flatpak install --user {}", saved(&name)),
        download: format!("{DOWNLOADS}/v{version}/{name}"),
    })
}

/// Only `X.Y.Z` reaches a file name or a command.
fn plain_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty() && part.len() <= 9 && part.bytes().all(|b| b.is_ascii_digit())
        })
}

/// `path` as a shell reads it: `~/...` under the home folder when nothing
/// in it needs quoting, else single-quoted.
fn shell_path(path: &Path, home: Option<&Path>) -> String {
    let plain = |text: &str| {
        text.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/-_.+@,:".contains(&b))
    };
    if let Some(rest) = home.and_then(|home| path.strip_prefix(home).ok())
        && let Some(rest) = rest.to_str()
        && plain(rest)
    {
        return format!("~/{rest}");
    }
    let text = path.to_string_lossy();
    if plain(&text) {
        return text.into_owned();
    }
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoNetwork;

    impl fastframe_update::Transport for NoNetwork {
        fn get(
            &self,
            _: &fastframe_update::Request<'_>,
        ) -> anyhow::Result<fastframe_update::Response> {
            panic!("cache tests must never send a request")
        }
    }

    #[test]
    fn updates_come_from_this_forks_releases() {
        assert_eq!(CONFIG.repository, "SSoggyTacoMan/rustispot");
        assert_eq!(
            DOWNLOADS,
            format!("https://github.com/{}/releases/download", CONFIG.repository)
        );
    }

    #[test]
    fn update_operations_reuse_the_client_for_the_same_proxy() {
        let cache = Mutex::new(None);
        let proxy = crate::settings::ProxyConfig::Off;
        let first = cached_updater(&cache, &proxy, || Ok(Updater::new(CONFIG, NoNetwork))).unwrap();
        let second = cached_updater(&cache, &proxy, || panic!("client was rebuilt")).unwrap();
        // Setting a test feed affects only the returned clone, not the cache.
        let local = Source::local("http://127.0.0.1:8123/").unwrap();
        assert_eq!(first.with_source(local.clone()).source(), &local);
        assert!(second.source().is_github());
    }

    #[test]
    fn proxy_changes_replace_the_client_and_failures_do_not_reuse_it() {
        let cache = Mutex::new(None);
        let off = crate::settings::ProxyConfig::Off;
        let system = crate::settings::ProxyConfig::System;
        cached_updater(&cache, &off, || Ok(Updater::new(CONFIG, NoNetwork))).unwrap();
        let error = cached_updater(&cache, &system, || anyhow::bail!("invalid proxy")).unwrap_err();
        assert_eq!(error.to_string(), "invalid proxy");
        assert!(cache.lock().unwrap().is_none());
        cached_updater(&cache, &system, || Ok(Updater::new(CONFIG, NoNetwork))).unwrap();
        cached_updater(&cache, &system, || panic!("replacement was not cached")).unwrap();
    }

    #[test]
    fn reapplying_system_proxy_rebuilds_the_cached_client() {
        let cache = Mutex::new(None);
        let proxy = crate::settings::ProxyConfig::System;
        cached_updater(&cache, &proxy, || Ok(Updater::new(CONFIG, NoNetwork))).unwrap();
        forget_cached_updater(&cache);
        assert!(cache.lock().unwrap().is_none());
        let mut rebuilt = false;
        cached_updater(&cache, &proxy, || {
            rebuilt = true;
            Ok(Updater::new(CONFIG, NoNetwork))
        })
        .unwrap();
        assert!(
            rebuilt,
            "the same policy must resolve the system proxy again"
        );
        cached_updater(&cache, &proxy, || panic!("replacement was not cached")).unwrap();
    }

    #[test]
    fn update_config_is_valid() {
        CONFIG.validate().unwrap();
        assert_eq!(CONFIG.current_version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn updates_require_the_release_signing_key() {
        assert!(
            CONFIG.publisher_key.is_some(),
            "updates must require a publisher signature"
        );
        CONFIG.validate().unwrap();
    }

    /// An AppImage may replace itself only because the release workflow
    /// builds the AppImages into the signed checksums.txt;
    /// packaging/test-release-names.py checks that side.
    #[test]
    fn appimages_update_themselves() {
        const { assert!(CONFIG.appimage) };
    }

    /// A start with nothing downloaded starts as usual.
    #[test]
    fn a_start_with_nothing_downloaded_installs_nothing() {
        assert!(!install_kept(true, Some(VERSION), Vec::new()));
    }

    #[test]
    fn only_this_forks_downloads_are_kept_for_the_next_start() {
        let parent =
            std::env::temp_dir().join(format!("rustispot-staged-test-{}", std::process::id()));
        let installation = |name: &str| Installation {
            executable: parent.join(name),
            kind: Kind::Portable,
        };
        let ours = installation("rustispot");
        let staged = |suffix: &str, installation: &Installation| {
            let folder = parent.join(format!(".rustispot-update-{suffix}"));
            std::fs::create_dir_all(&folder).unwrap();
            let record = serde_json::json!({ "installation": installation });
            std::fs::write(folder.join(STAGED), record.to_string()).unwrap();
            folder
        };
        // Left over from before the fork's own download.
        let upstream = staged("0000000000000001", &ours);
        let before = kept_downloads(&parent).unwrap();
        let downloaded = staged("0000000000000002", &ours);
        mark_downloads(&parent, &before);
        let sibling = staged("0000000000000003", &installation("other"));
        let taken = staged("0000000000000004", &ours);
        std::fs::write(taken.join(HANDOFF), "{}").unwrap();

        reject_foreign_downloads(&parent, &ours).unwrap();
        assert!(!upstream.join(STAGED).exists());
        assert!(downloaded.join(STAGED).exists());
        assert!(sibling.join(STAGED).exists(), "another copy's record");
        assert!(taken.join(STAGED).exists(), "a helper's folder is its own");
        std::fs::remove_dir_all(&parent).unwrap();
        assert!(reject_foreign_downloads(&parent, &ours).is_err());
    }

    #[test]
    fn a_bundle_stages_beside_itself() {
        let installation = Installation {
            executable: PathBuf::from("/Applications/RustiSpot.app/Contents/MacOS/RustiSpot"),
            kind: Kind::MacBundle,
        };
        assert_eq!(
            staging_parent(&installation),
            Some(PathBuf::from("/Applications"))
        );
    }

    /// Same-major releases follow the automatic update preference.
    #[test]
    fn a_newer_release_installs_on_its_own_unless_the_person_went_back() {
        let major: u64 = VERSION.split('.').next().unwrap().parse().unwrap();
        let next = format!("{major}.999.0");
        assert_eq!(offer(&next, true, Some(VERSION)), Offer::Automatic);
        assert_ne!(offer(&next, false, Some(VERSION)), Offer::Automatic);
        // Went back from `next`: offered, never installed on its own, and
        // its download is not installed at the next start either.
        assert_ne!(offer(&next, true, Some(&next)), Offer::Automatic);
        assert!(!policy::installs_at_start(
            VERSION,
            &next,
            true,
            Some(&next),
            true
        ));
        assert!(policy::installs_at_start(
            VERSION,
            &next,
            true,
            Some(VERSION),
            true
        ));
    }

    #[test]
    fn only_a_fork_bundle_offers_an_install_command() {
        for manager in [
            Manager::Apt,
            Manager::Aur,
            Manager::Dnf,
            Manager::Zypper,
            Manager::Cargo,
            Manager::Homebrew,
            Manager::HomebrewCask,
            Manager::Nix,
            Manager::Pacman,
            Manager::Snap,
        ] {
            assert_eq!(
                route(Some(manager), "1.0.0", "x86_64", |_| unreachable!()),
                None
            );
        }
        assert_eq!(route(None, "1.0.0", "x86_64", |_| unreachable!()), None);
        for arch in ["x86_64", "aarch64"] {
            let bundle = route(Some(Manager::Flatpak), "1.0.0", arch, |file| {
                format!("~/Downloads/{file}")
            })
            .unwrap();
            let name = format!("rustispot-v1.0.0-{arch}.flatpak");
            assert_eq!(
                bundle.download,
                format!(
                    "https://github.com/SSoggyTacoMan/rustispot/releases/download/v1.0.0/{name}"
                )
            );
            assert_eq!(
                bundle.command,
                format!("flatpak install --user ~/Downloads/{name}")
            );
        }
    }

    #[test]
    fn only_stable_versions_and_supported_architectures_reach_the_command() {
        assert!(plain_version("10.0.123"));
        for bad in [
            "0.18",
            "0.18.0-rc.1",
            "0.18.0;rm",
            "v0.18.0",
            "",
            "0..1",
            "1.2.3.4",
        ] {
            assert_eq!(
                route(Some(Manager::Flatpak), bad, "x86_64", |_| unreachable!()),
                None
            );
        }
        assert_eq!(
            route(Some(Manager::Flatpak), "1.0.0", "armv7", |_| unreachable!()),
            None
        );
    }

    #[test]
    fn download_paths_are_pasted_as_one_word() {
        let home = Path::new("/home/ana");
        assert_eq!(
            shell_path(Path::new("/home/ana/Downloads/a.deb"), Some(home)),
            "~/Downloads/a.deb"
        );
        assert_eq!(
            shell_path(Path::new("/home/ana/Scaricati/a.deb"), None),
            "/home/ana/Scaricati/a.deb"
        );
        assert_eq!(
            shell_path(Path::new("/home/ana/My Downloads/a.deb"), Some(home)),
            "'/home/ana/My Downloads/a.deb'"
        );
        assert_eq!(
            shell_path(Path::new("/home/an'a/D/a.deb"), None),
            r"'/home/an'\''a/D/a.deb'"
        );
    }
}
