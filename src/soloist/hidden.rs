//! Keeps a paired Soloist off the local network.
//!
//! Soloist announces itself over mDNS as `_spotify-connect._tcp` for as long
//! as it runs, with no option not to, so everyone on the network sees this
//! computer as a speaker. Only the first pairing needs that: a paired
//! Soloist signs in with its saved session, and the account's own devices
//! find it through Spotify.
//!
//! On macOS the paired child therefore starts under a sandbox profile that
//! allows everything but sending to the mDNS port, which also ends its
//! search for Cast devices. Name lookups go through the system's resolver
//! and are not affected. Linux and Windows have no such per-process rule an
//! ordinary user can set, so Soloist is still announced there.
use std::path::Path;
use tokio::process::Command;

#[cfg(target_os = "macos")]
const SANDBOX: &str = "/usr/bin/sandbox-exec";
#[cfg(target_os = "macos")]
const PROFILE: &str =
    r#"(version 1) (allow default) (deny network-outbound (remote udp "*:5353"))"#;

/// Whether this computer can start a program that cannot announce itself.
/// macOS calls the tool deprecated, so it is tried rather than trusted.
pub async fn available() -> bool {
    #[cfg(target_os = "macos")]
    {
        let works = Command::new(SANDBOX)
            .args(["-p", PROFILE, "/usr/bin/true"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .status();
        let works = tokio::time::timeout(std::time::Duration::from_secs(5), works)
            .await
            .is_ok_and(|status| status.is_ok_and(|status| status.success()));
        if !works {
            log::warn!("Soloist stays visible on the local network: {SANDBOX} does not work here");
        }
        works
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Starts `program`, off the local network when `hidden`. The sandbox tool
/// becomes the program, so the child keeps its PID and its name.
pub fn command(program: &Path, hidden: bool) -> Command {
    #[cfg(target_os = "macos")]
    if hidden {
        let mut command = Command::new(SANDBOX);
        command.args(["-p", PROFILE]).arg(program);
        return command;
    }
    let _ = hidden;
    Command::new(program)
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
        assert!(available().await, "macOS still has its sandbox tool");
        let send = |hidden: bool, port: u16| async move {
            let script = r#"
                use IO::Socket::INET;
                my $s = IO::Socket::INET->new(Proto => "udp") or die;
                my $to = sockaddr_in($ARGV[0], inet_aton("127.0.0.1"));
                exit(defined($s->send("x", 0, $to)) ? 0 : 7);
            "#;
            command(Path::new("/usr/bin/perl"), hidden)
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
}
