//! Keeps a paired Soloist off the local network.
//!
//! Soloist announces itself over mDNS as `_spotify-connect._tcp` for as long
//! as it runs, with no option not to, so everyone on the network sees this
//! computer as a speaker. Only the first pairing needs that: a paired
//! Soloist signs in with its saved session, and the account's own devices
//! find it through Spotify.
//!
//! A paired child is therefore kept from sending to the mDNS port, and from
//! nothing else, which also ends its search for Cast devices. Name lookups
//! go through the system's resolver and are not affected.
//!
//! - macOS starts it under a sandbox profile. Any user may do that.
//! - Windows and Linux need an administrator once, so nothing happens there
//!   until the listener says yes and the system has asked for permission:
//!   - Windows gets one outbound firewall rule for the program. It names a
//!     path, so the hidden player runs from a copy at a path that stays the
//!     same from build to build.
//!   - Linux gets a systemd unit that puts one nftables rule on a slice of
//!     the user's own, and a polkit rule that lets this user start that unit
//!     and do nothing else with it. The hidden player starts in the slice.
//!
//! Both only ever block, and both can be taken out again from Settings.
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tokio::process::Command;

/// Who on the local network can see this computer's Soloist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Network {
    /// Everyone, and this computer offers no way to change that.
    #[default]
    Announced,
    /// Everyone, until an administrator allows the rule.
    CanAsk,
    /// Everyone: the rule is there but does nothing, as with the firewall off.
    Ineffective,
    /// Nobody, once it is paired.
    Hidden,
}

/// Why an administrator's rule did not change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The system's question was closed or answered with no.
    Declined,
    Failed,
}

/// Whether hiding was an administrator's decision, which can be undone.
pub const REVERSIBLE: bool = cfg!(any(windows, target_os = "linux"));

/// Whether the live rule can be dropped while Soloist keeps running, such as
/// by a full firewall reload on Linux.
pub const CAN_DROP_LIVE: bool = cfg!(target_os = "linux");

static READY: AtomicBool = AtomicBool::new(false);
/// Whether the last look found no rule at all.
static GONE: AtomicBool = AtomicBool::new(false);
/// Counts changes to the rule, so a look that began before one is not
/// believed after it.
static CHANGES: AtomicU64 = AtomicU64::new(0);
/// Numbers looks in the order they start, so an older look that returns late
/// is not believed over a newer one.
static LOOKS: AtomicU64 = AtomicU64::new(0);

/// Whether Soloist can start hidden right now, as [`check`] last found.
pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// Whether a hidden Soloist should be seen again: the rule is gone, not only
/// failing. One look that failed is no reason to announce it.
pub fn gone() -> bool {
    GONE.load(Ordering::Relaxed)
}

fn note(network: Network) {
    READY.store(network == Network::Hidden, Ordering::Relaxed);
    let gone = !matches!(network, Network::Hidden | Network::Ineffective);
    GONE.store(gone, Ordering::Relaxed);
}

/// How many times the rule was changed since the app started.
pub fn changes() -> u64 {
    CHANGES.load(Ordering::SeqCst)
}

/// Looks at what this computer can do now. `root` holds Soloist's builds.
pub async fn check(root: &Path) -> Network {
    look(root).await.0
}

/// As [`check`], with the [`changes`] it was true after: what comes of a
/// later change is told apart from it. The look's number is taken before its
/// first probe, so that ordering is kept across looks.
pub async fn look(root: &Path) -> (Network, u64, u64) {
    let seq = LOOKS.fetch_add(1, Ordering::SeqCst) + 1;
    loop {
        let before = changes();
        let network = if platform::ready(root).await {
            Network::Hidden
        } else if platform::installed(root).await {
            Network::Ineffective
        } else if platform::can_ask().await {
            Network::CanAsk
        } else {
            Network::Announced
        };
        if changes() == before {
            note(network);
            return (network, before, seq);
        }
    }
}

/// Puts the rule in place, or takes it out. The system asks for an
/// administrator, so this waits for an answer that may take a while.
pub async fn set(root: &Path, hide: bool) -> Result<(), Refused> {
    let changed = platform::set(root, hide).await;
    CHANGES.fetch_add(1, Ordering::SeqCst);
    changed?;
    let network = check(root).await;
    let done = if hide {
        network == Network::Hidden
    } else {
        !matches!(network, Network::Hidden | Network::Ineffective)
    };
    if done {
        Ok(())
    } else {
        log::warn!("The rule for Soloist changed, but it is {network:?}");
        Err(Refused::Failed)
    }
}

/// Starts `program`, off the local network when `hidden`. The tool that
/// hides it becomes the program, so the child keeps its PID and its name.
pub async fn command(program: &Path, root: &Path, hidden: bool) -> std::io::Result<Command> {
    if hidden {
        platform::command(program, root).await
    } else {
        Ok(Command::new(program))
    }
}

/// Runs a system tool without a window and says whether it succeeded.
#[cfg(any(target_os = "linux", target_os = "macos", all(windows, test)))]
async fn succeeds(mut command: Command) -> bool {
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let status = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .status();
    tokio::time::timeout(std::time::Duration::from_secs(10), status)
        .await
        .is_ok_and(|status| status.is_ok_and(|status| status.success()))
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{Command, Path, Refused, succeeds};

    const SANDBOX: &str = "/usr/bin/sandbox-exec";
    const PROFILE: &str =
        r#"(version 1) (allow default) (deny network-outbound (remote udp "*:5353"))"#;

    /// macOS calls the tool deprecated, so it is tried rather than trusted.
    pub async fn ready(_: &Path) -> bool {
        let mut command = Command::new(SANDBOX);
        command.args(["-p", PROFILE, "/usr/bin/true"]);
        let works = succeeds(command).await;
        if !works {
            log::warn!("Soloist stays visible on the local network: {SANDBOX} does not work here");
        }
        works
    }

    pub async fn installed(_: &Path) -> bool {
        false
    }

    pub async fn can_ask() -> bool {
        false
    }

    pub async fn set(_: &Path, _: bool) -> Result<(), Refused> {
        Err(Refused::Failed)
    }

    pub async fn command(program: &Path, _: &Path) -> std::io::Result<Command> {
        let mut command = Command::new(SANDBOX);
        command.args(["-p", PROFILE]).arg(program);
        Ok(command)
    }
}

#[cfg(windows)]
mod platform {
    use super::{Command, Path, Refused};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::PathBuf;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError};
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, INFINITE, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };

    const PROFILES: &str =
        r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy";

    /// Where the hidden player runs from, whatever its build.
    pub(super) fn fixed(root: &Path) -> PathBuf {
        // The firewall cannot resolve a short 8.3 name, nor the `\\?\` form.
        let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let plain = root
            .to_str()
            .and_then(|path| path.strip_prefix(r"\\?\"))
            .filter(|path| !path.starts_with(r"UNC\"))
            .map(PathBuf::from);
        plain.unwrap_or(root).join("hidden").join("soloist.exe")
    }

    /// The rule's name says which program it is for, so finding the name is
    /// finding the rule, in any language Windows answers in.
    fn rule(root: &Path) -> String {
        use sha2::{Digest, Sha256};
        let path = fixed(root).to_string_lossy().to_lowercase();
        let digest = format!("{:x}", Sha256::digest(path.as_bytes()));
        format!(
            "Spotifast - Soloist off the local network ({})",
            &digest[..8]
        )
    }

    fn system32() -> PathBuf {
        let mut buffer = [0u16; 260];
        // SAFETY: the buffer is as long as the call is told.
        let length =
            unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
        if length == 0 || length > buffer.len() {
            return PathBuf::from(r"C:\Windows\System32");
        }
        std::ffi::OsString::from_wide(&buffer[..length]).into()
    }

    pub(super) fn netsh() -> PathBuf {
        system32().join("netsh.exe")
    }

    /// What `netsh` is asked to do. A path cannot hold a quotation mark.
    pub(super) fn arguments(root: &Path, hide: bool) -> String {
        let name = rule(root);
        if hide {
            format!(
                "advfirewall firewall add rule name=\"{name}\" dir=out action=block \
                 program=\"{}\" protocol=UDP remoteport=5353",
                fixed(root).display()
            )
        } else {
            format!("advfirewall firewall delete rule name=\"{name}\"")
        }
    }

    /// A rule does nothing while the firewall is off, as it is under some
    /// other security programs.
    async fn firewall_on() -> bool {
        for profile in ["DomainProfile", "PublicProfile", "StandardProfile"] {
            let answer = Command::new(system32().join("reg.exe"))
                .arg("query")
                .arg(format!(r"{PROFILES}\{profile}"))
                .args(["/v", "EnableFirewall"])
                .creation_flags(0x08000000)
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output()
                .await;
            let on = answer.is_ok_and(|answer| {
                String::from_utf8_lossy(&answer.stdout)
                    .trim_end()
                    .ends_with("0x1")
            });
            if !on {
                return false;
            }
        }
        true
    }

    /// The rule as the registry holds it, which any user may read and which
    /// reads the same in every language.
    async fn stored(root: &Path) -> Option<String> {
        let name = rule(root);
        let answer = Command::new(system32().join("reg.exe"))
            .arg("query")
            .arg(format!(r"{PROFILES}\FirewallRules"))
            .args(["/d", "/f", &name])
            .creation_flags(0x08000000)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true)
            .output()
            .await
            .ok()?;
        String::from_utf8_lossy(&answer.stdout)
            .lines()
            .find(|line| line.contains(&name))
            .map(str::to_owned)
    }

    /// Whether a stored rule is switched on and blocks. Its name holds the
    /// path's digest, so it is about the right program.
    pub(super) fn blocks(rule: &str) -> bool {
        ["Action=Block", "Active=TRUE", "Dir=Out", "RPort=5353"]
            .iter()
            .all(|part| {
                rule.split('|')
                    .any(|field| field.eq_ignore_ascii_case(part))
            })
    }

    pub async fn ready(root: &Path) -> bool {
        stored(root).await.is_some_and(|rule| blocks(&rule)) && firewall_on().await
    }

    pub async fn installed(root: &Path) -> bool {
        stored(root).await.is_some()
    }

    pub async fn can_ask() -> bool {
        firewall_on().await
    }

    pub async fn set(root: &Path, hide: bool) -> Result<(), Refused> {
        if hide && let Some(folder) = fixed(root).parent() {
            tokio::fs::create_dir_all(folder)
                .await
                .map_err(|_| Refused::Failed)?;
        }
        let arguments = arguments(root, hide);
        tokio::task::spawn_blocking(move || as_administrator(&netsh(), &arguments))
            .await
            .map_err(|_| Refused::Failed)?
    }

    /// Runs `program` behind Windows' own permission prompt and waits.
    fn as_administrator(program: &Path, arguments: &str) -> Result<(), Refused> {
        let wide = |text: &std::ffi::OsStr| -> Vec<u16> {
            text.encode_wide().chain(std::iter::once(0)).collect()
        };
        let verb = wide("runas".as_ref());
        let file = wide(program.as_os_str());
        let parameters = wide(arguments.as_ref());
        // SAFETY: an all-zero SHELLEXECUTEINFOW is valid, the strings outlive
        // the call, and the process handle it gives back is closed once.
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.lpParameters = parameters.as_ptr();
            if ShellExecuteExW(&mut info) == 0 {
                return Err(if GetLastError() == ERROR_CANCELLED {
                    Refused::Declined
                } else {
                    Refused::Failed
                });
            }
            if info.hProcess.is_null() {
                return Err(Refused::Failed);
            }
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut code = 1;
            let known = GetExitCodeProcess(info.hProcess, &mut code) != 0;
            CloseHandle(info.hProcess);
            if known && code == 0 {
                Ok(())
            } else {
                Err(Refused::Failed)
            }
        }
    }

    /// The build, copied to the path the rule is for.
    pub async fn command(program: &Path, root: &Path) -> std::io::Result<Command> {
        let hidden = fixed(root);
        if let Some(folder) = hidden.parent() {
            tokio::fs::create_dir_all(folder).await?;
        }
        tokio::fs::copy(program, &hidden).await?;
        Ok(Command::new(hidden))
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{Command, Path, Refused, succeeds};
    use std::path::PathBuf;
    use std::time::Duration;

    const SLICE: &str = "spotifastsoloist.slice";
    /// Run as root. They take nothing from Spotifast: who asked comes from
    /// pkexec, and everything else is written there.
    pub(super) const INSTALL: &str = include_str!("hidden-install.sh");
    pub(super) const REMOVE: &str = include_str!("hidden-remove.sh");

    pub(super) fn uid() -> u32 {
        // SAFETY: getuid cannot fail and touches no memory.
        unsafe { libc::getuid() }
    }

    fn unit() -> String {
        format!("spotifast-hide-soloist-{}.service", uid())
    }

    fn tool(name: &str) -> Option<PathBuf> {
        ["/usr/bin", "/bin", "/usr/sbin", "/sbin"]
            .iter()
            .map(|folder| Path::new(folder).join(name))
            .find(|path| path.exists())
    }

    fn run(tool: &Path, arguments: &[&str]) -> Command {
        let mut command = Command::new(tool);
        command.args(arguments);
        command
    }

    /// What a tool that succeeds prints.
    async fn says(mut command: Command) -> Option<String> {
        let output = command
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(Duration::from_secs(10), output)
            .await
            .ok()?
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// The rule is on the slice's place among the control groups and lasts
    /// as long as the slice does, so the unit runs before every start.
    pub async fn ready(_: &Path) -> bool {
        if !installed(Path::new("")).await {
            return false;
        }
        let (Some(systemctl), Some(systemd_run)) = (tool("systemctl"), tool("systemd-run")) else {
            return false;
        };
        if !succeeds(run(&systemctl, &["--user", "start", SLICE])).await {
            return false;
        }
        let uid = uid();
        let expected = format!("/user.slice/user-{uid}.slice/user@{uid}.service/{SLICE}");
        let show = ["--user", "show", "-p", "ControlGroup", "--value", SLICE];
        let place = says(run(&systemctl, &show)).await;
        if place.as_ref() != Some(&expected) {
            log::warn!("Soloist stays visible: its control group would be {place:?}");
            return false;
        }
        // polkit takes a moment to read a rule that has just been written.
        for wait in [0, 500, 1500, 3000] {
            tokio::time::sleep(Duration::from_millis(wait)).await;
            if succeeds(run(&systemctl, &["start", "--no-ask-password", &unit()])).await {
                let nothing = tool("true").unwrap_or_else(|| "/bin/true".into());
                return succeeds(scope(&systemd_run, &nothing)).await;
            }
        }
        log::warn!("Soloist stays visible: {} did not start", unit());
        false
    }

    pub async fn installed(_: &Path) -> bool {
        Path::new("/etc/systemd/system").join(unit()).exists()
    }

    pub async fn can_ask() -> bool {
        let sandboxed = Path::new("/.flatpak-info").exists() || std::env::var_os("SNAP").is_some();
        let missing = ["pkexec", "nft", "systemctl", "systemd-run"]
            .iter()
            .any(|name| tool(name).is_none());
        if sandboxed || missing || !Path::new("/run/systemd/system").exists() {
            return false;
        }
        let Some(pkaction) = tool("pkaction") else {
            return false;
        };
        says(run(&pkaction, &["--version"]))
            .await
            .is_some_and(|answer| reads_rules(&answer))
    }

    /// Whether the polkit that gave `answer` reads rule files: 0.106 and
    /// later, counted 121, 122 and so on since. An older one could only let
    /// the user start every unit, so it is not asked.
    pub(super) fn reads_rules(answer: &str) -> bool {
        let version = answer.split_whitespace().last().unwrap_or_default();
        let mut parts = version.split('.').map_while(|part| part.parse().ok());
        match (parts.next(), parts.next()) {
            (Some(0), Some(minor)) => minor >= 106,
            (Some(0) | None, _) => false,
            (Some(_), _) => true,
        }
    }

    pub async fn set(_: &Path, hide: bool) -> Result<(), Refused> {
        let pkexec = tool("pkexec").ok_or(Refused::Failed)?;
        let script = if hide { INSTALL } else { REMOVE };
        let status = run(&pkexec, &["/bin/sh", "-c", script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .status()
            .await
            .map_err(|_| Refused::Failed)?;
        match status.code() {
            Some(0) => Ok(()),
            // Closed, or nobody here may answer it.
            Some(126 | 127) => Err(Refused::Declined),
            code => {
                log::warn!("Changing Soloist's network rule failed: {code:?}");
                Err(Refused::Failed)
            }
        }
    }

    /// `systemd-run` moves itself into a scope, then becomes `program`.
    pub(super) fn scope(systemd_run: &Path, program: &Path) -> Command {
        let mut command = run(systemd_run, &["--user", "--scope", "--quiet", "--collect"]);
        // Without a description of its own the scope takes the whole command
        // line, Soloist's key with it, and the journal keeps that.
        command
            .args(["--description", "Spotify Soloist, for Spotifast"])
            .arg(format!("--slice={SLICE}"))
            .arg("--")
            .arg(program);
        command
    }

    pub async fn command(program: &Path, _: &Path) -> std::io::Result<Command> {
        let systemd_run = tool("systemd-run")
            .ok_or_else(|| std::io::Error::other("systemd-run is no longer installed"))?;
        Ok(scope(&systemd_run, program))
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod platform {
    use super::{Command, Path, Refused};

    pub async fn ready(_: &Path) -> bool {
        false
    }

    pub async fn installed(_: &Path) -> bool {
        false
    }

    pub async fn can_ask() -> bool {
        false
    }

    pub async fn set(_: &Path, _: bool) -> Result<(), Refused> {
        Err(Refused::Failed)
    }

    pub async fn command(program: &Path, _: &Path) -> std::io::Result<Command> {
        Ok(Command::new(program))
    }
}

/// Whether someone has paired the Soloist that keeps its data here: it makes
/// a folder for each account that signs in.
pub fn paired(data: &Path) -> bool {
    std::fs::read_dir(data.join("settings").join("Users"))
        .is_ok_and(|mut users| users.next().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_soloist_someone_signed_in_to_counts_as_paired() {
        let data =
            std::env::temp_dir().join(format!("soloist-paired-test-{}", rand::random::<u64>()));
        assert!(!paired(&data), "no data yet");
        let users = data.join("settings").join("Users");
        std::fs::create_dir_all(&users).unwrap();
        assert!(!paired(&data), "started, never paired");
        std::fs::create_dir(users.join("listener-user")).unwrap();
        assert!(paired(&data));
        std::fs::remove_dir_all(data).unwrap();
    }

    /// The program itself runs, with its arguments, and can do all it could
    /// before except send to the mDNS port.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn a_hidden_program_runs_but_cannot_announce_itself() {
        let root = Path::new("/");
        assert_eq!(
            check(root).await,
            Network::Hidden,
            "macOS still has its sandbox tool"
        );
        let send = |hidden: bool, port: u16| async move {
            let script = r#"
                use IO::Socket::INET;
                my $s = IO::Socket::INET->new(Proto => "udp") or die;
                my $to = sockaddr_in($ARGV[0], inet_aton("127.0.0.1"));
                exit(defined($s->send("x", 0, $to)) ? 0 : 7);
            "#;
            command(Path::new("/usr/bin/perl"), root, hidden)
                .await
                .unwrap()
                .args(["-e", script, &port.to_string()])
                .status()
                .await
                .unwrap()
                .code()
        };
        assert_eq!(send(false, 5353).await, Some(0), "mDNS is open otherwise");
        assert_eq!(send(true, 5353).await, Some(7), "nothing is announced");
        assert_eq!(send(true, 5354).await, Some(0), "other traffic goes out");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_polkit_that_reads_rules_is_asked() {
        for (answer, reads) in [
            ("pkaction version 0.105", false),
            ("pkaction version 0.106", true),
            ("pkaction version 0.120", true),
            ("pkaction version 124", true),
            ("pkaction version 126.1", true),
            ("", false),
        ] {
            assert_eq!(platform::reads_rules(answer), reads, "{answer:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_rule_that_is_off_or_allows_does_not_count() {
        let rule = "    {A}    REG_SZ    v2.33|Action=Block|Active=TRUE|Dir=Out|Protocol=17|\
                    RPort=5353|App=C:\\soloist.exe|Name=Spotifast|";
        assert!(platform::blocks(rule));
        assert!(!platform::blocks(
            &rule.replace("Active=TRUE", "Active=FALSE")
        ));
        assert!(!platform::blocks(
            &rule.replace("Action=Block", "Action=Allow")
        ));
    }

    /// The key is on Soloist's command line, which systemd would otherwise
    /// copy into the scope's description and the journal.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_scope_never_takes_soloists_key_for_its_description() {
        let command = platform::scope(Path::new("systemd-run"), Path::new("soloist"));
        let arguments: Vec<_> = command.as_std().get_args().collect();
        let own = arguments.iter().position(|part| *part == "--").unwrap();
        assert!(arguments[..own].contains(&"--description".as_ref()));
    }

    /// A rule that is there but failed a look keeps a hidden Soloist hidden.
    /// Only one that was taken out shows it again.
    #[test]
    fn a_failed_look_does_not_announce_a_hidden_soloist() {
        for (network, starts_hidden, shows) in [
            (Network::Hidden, true, false),
            (Network::Ineffective, false, false),
            (Network::CanAsk, false, true),
            (Network::Announced, false, true),
        ] {
            note(network);
            assert_eq!((ready(), gone()), (starts_hidden, shows), "{network:?}");
        }
    }

    /// What the rule is for, tried for real. It changes this computer's
    /// firewall and needs an administrator, so only CI runs it.
    #[cfg(any(windows, target_os = "linux"))]
    #[tokio::test]
    #[ignore = "changes this computer's firewall"]
    async fn the_rule_stops_announcements_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("soloist-rule-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&root).unwrap();
        let me = std::env::current_exe().unwrap();
        let arrives = |hidden: bool, port: u16| {
            let (root, me) = (root.clone(), me.clone());
            async move {
                command(&me, &root, hidden)
                    .await
                    .unwrap()
                    .args(["--ignored", "--exact"])
                    .arg("soloist::hidden::tests::sends_and_listens")
                    .env("SPOTIFAST_TEST_PORT", port.to_string())
                    .status()
                    .await
                    .unwrap()
                    .success()
            }
        };
        assert_eq!(check(&root).await, Network::CanAsk);
        assert!(arrives(false, 5353).await, "mDNS works here");
        apply(&root, true).await;
        assert_eq!(check(&root).await, Network::Hidden);
        assert!(!arrives(true, 5353).await, "nothing is announced");
        assert!(arrives(true, 5399).await, "other traffic goes out");
        assert!(arrives(false, 5353).await, "other programs are untouched");
        apply(&root, false).await;
        assert_eq!(check(&root).await, Network::CanAsk, "and out again");
        let _ = std::fs::remove_dir_all(root);
    }

    /// [`set`] without the system's question: CI is an administrator.
    #[cfg(windows)]
    async fn apply(root: &Path, hide: bool) {
        let mut command = Command::new(platform::netsh());
        command.raw_arg(platform::arguments(root, hide));
        if hide {
            // The firewall only takes a path it can resolve.
            std::fs::create_dir_all(platform::fixed(root).parent().unwrap()).unwrap();
        }
        assert!(succeeds(command).await);
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }

    #[cfg(target_os = "linux")]
    async fn apply(_: &Path, hide: bool) {
        let script = if hide {
            platform::INSTALL
        } else {
            platform::REMOVE
        };
        let mut command = Command::new("sudo");
        command
            .args(["-n", "env"])
            .arg(format!("PKEXEC_UID={}", platform::uid()))
            .args(["/bin/sh", "-c", script]);
        assert!(succeeds(command).await);
    }

    /// The child of the test above. It passes when a packet it multicasts
    /// comes back to it.
    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    #[ignore = "started by the_rule_stops_announcements_and_nothing_else"]
    fn sends_and_listens() {
        use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
        use std::time::{Duration, Instant};
        let port = std::env::var("SPOTIFAST_TEST_PORT").map_or(5399, |port| port.parse().unwrap());
        let group = Ipv4Addr::new(224, 0, 0, 251);
        // Shared, as the system's own mDNS service may hold the port too.
        let listener = socket2::Socket::new(
            socket2::Domain::IPV4,
            socket2::Type::DGRAM,
            Some(socket2::Protocol::UDP),
        )
        .unwrap();
        listener.set_reuse_address(true).unwrap();
        listener
            .bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port).into())
            .unwrap();
        let listener: UdpSocket = listener.into();
        listener
            .join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED)
            .unwrap();
        listener
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let tag = rand::random::<u64>().to_le_bytes();
        // Linux refuses a dropped packet here; Windows lets it vanish.
        UdpSocket::bind("0.0.0.0:0")
            .unwrap()
            .send_to(&tag, (group, port))
            .expect("sent");
        let mut buffer = [0; 1500];
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end {
            match listener.recv(&mut buffer) {
                Ok(length) if buffer[..length] == tag => return,
                Ok(_) => {}
                Err(_) => break,
            }
        }
        panic!("the packet never arrived");
    }
}
