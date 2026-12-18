//! Development-only internet pairing. The reverse tunnel reaches one random
//! loopback HTTP listener. It cannot reach settings, files, or the desktop UI.
use super::{egui, net::Server};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

// https://tunnl.gg/docs (ED25519 SHA256:5uQ6VobmUpY4wyMmm5jnAwFtt3aX06WYDDM4ER+2WUw).
// This is the provider's public host key, not a device or user identity.
const PIN:&str="proxy.tunnl.gg ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIN3HFkIcqgWI6Sa1E31KiUbcfcrX/5MZl4LnaQnUYL8K\n";

#[derive(Default)]
pub(crate) struct WideArea {
    pub(super) open: bool,
    pub(super) failed: bool,
    pub(super) starting: Option<Attempt>,
}

pub(super) struct Attempt {
    pub(super) sid: String,
    result: Receiver<Result<Server, ()>>,
    _cancel: mpsc::Sender<()>,
}

impl Attempt {
    pub(super) fn start(ctx: &egui::Context, sid: String) -> Result<Self, ()> {
        let (send, result) = mpsc::channel();
        let (cancel, signal) = mpsc::channel();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("remote-pair".into())
            .spawn(move || {
                let outcome = launch(&ctx, signal);
                let _ = send.send(outcome);
                ctx.request_repaint();
            })
            .map_err(|_| ())?;
        Ok(Self {
            sid,
            result,
            _cancel: cancel,
        })
    }
    pub(super) fn result(&self) -> Option<Result<Server, ()>> {
        match self.result.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Disconnected) => Some(Err(())),
            Err(TryRecvError::Empty) => None,
        }
    }
}

struct KnownHosts(PathBuf);
impl Drop for KnownHosts {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
impl KnownHosts {
    fn new() -> Result<Self, ()> {
        let path = std::env::temp_dir().join(format!("mc-{}.hosts", uuid::Uuid::new_v4()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| ())?;
        let guard = Self(path);
        file.write_all(PIN.as_bytes()).map_err(|_| ())?;
        Ok(guard)
    }
}

pub(super) struct Tunnel {
    child: Child,
    _pin: KnownHosts,
    #[cfg(windows)]
    _guard: Option<std::os::windows::io::OwnedHandle>,
    registered: Receiver<String>,
}
impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Tunnel {
    pub(super) fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
            && matches!(self.registered.try_recv(), Err(TryRecvError::Empty))
    }
}

fn executable() -> Result<PathBuf, ()> {
    #[cfg(windows)]
    let paths = [
        r"C:\Program Files\OpenSSH\ssh.exe",
        r"C:\Windows\System32\OpenSSH\ssh.exe",
    ];
    #[cfg(not(windows))]
    let paths = ["/usr/bin/ssh"];
    paths
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .ok_or(())
}

fn registration(line: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    if value["event"] != "tunnel" {
        return None;
    }
    let host = value["url"].as_str()?.strip_prefix("https://")?;
    let label = host.strip_suffix(".tunnl.gg")?;
    if !(8..=63).contains(&label.len())
        || label.starts_with('-')
        || label.ends_with('-')
        || !label
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return None;
    }
    Some(host.to_owned())
}

fn launch(ctx: &egui::Context, signal: Receiver<()>) -> Result<Server, ()> {
    let tcp = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| ())?;
    let port = tcp.local_addr().map_err(|_| ())?.port();
    let pin = KnownHosts::new()?;
    let path = pin.0.to_str().ok_or(())?.replace('\\', "/");
    if path.contains(['%', '"', '\n', '\r', '$']) {
        return Err(());
    }
    let mut cmd = Command::new(executable()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    // No key material, agent, shell, local ssh config, or user-supplied command.
    if let Ok(addr) = std::env::var("MC_RELAY_SOURCE_IPV4") {
        let source = addr.parse::<Ipv4Addr>().map_err(|_| ())?;
        if !source.is_private() {
            return Err(());
        }
        cmd.arg("-b").arg(source.to_string());
    }
    cmd.args([
        "-4",
        "-F",
        "none",
        "-T",
        "-o",
        &format!("UserKnownHostsFile=\"{path}\""),
        "-o",
        "GlobalKnownHostsFile=none",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "HostKeyAlgorithms=ssh-ed25519",
        "-o",
        "IdentitiesOnly=yes",
        "-o",
        "IdentityAgent=none",
        "-o",
        "PubkeyAuthentication=no",
        "-o",
        "BatchMode=yes",
        "-o",
        "ExitOnForwardFailure=yes",
        "-o",
        "ServerAliveInterval=10",
        "-o",
        "ServerAliveCountMax=3",
        "-o",
        "ConnectTimeout=15",
        "-o",
        "ForwardAgent=no",
        "-R",
        &format!("80:127.0.0.1:{port}"),
        "guest@proxy.tunnl.gg",
        "output=json",
    ]);
    let child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ())?;
    let (tx, registered) = mpsc::sync_channel(1);
    let mut tunnel = Tunnel {
        child,
        _pin: pin,
        registered,
        #[cfg(windows)]
        _guard: None,
    };
    #[cfg(windows)]
    {
        tunnel._guard =
            Some(meeting_copilot_native::child_job::attach(&tunnel.child).map_err(|_| ())?);
    }
    let output = tunnel.child.stdout.take().ok_or(())?;
    thread::Builder::new()
        .name("relay-status".into())
        .spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                let mut line = String::new();
                if !matches!((&mut reader).take(16384).read_line(&mut line),Ok(n) if n>0 && n<16384)
                {
                    break;
                }
                if let Some(host) = registration(&line) {
                    if tx.try_send(host).is_err() {
                        break;
                    }
                }
            }
        })
        .map_err(|_| ())?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(45)
        && matches!(signal.try_recv(), Err(TryRecvError::Empty))
    {
        match tunnel.registered.recv_timeout(Duration::from_millis(120)) {
            Ok(host) => return Server::relay(ctx, tcp, host, tunnel),
            Err(mpsc::RecvTimeoutError::Timeout) => (),
            Err(_) => break,
        }
    }
    Err(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_registered_free_tls_domain_is_an_origin() {
        let event = |s: &str| {
            serde_json::json!({"event":"tunnel","url":format!("https://{s}")}).to_string()
        };
        let host = "trial-public-01234567.tunnl.gg";
        assert_eq!(registration(&event(host)).as_deref(), Some(host));
        for other in [
            "anything.example.org",
            "x.tunnl.gg",
            "abcdefgh.tunnl.gg:443",
            "abcdefgh.tunnl.gg.attacker",
            "a1234567@a.tunnl.gg",
            "https://abcdefgh.tunnl.gg",
            "abcd1234..tunnl.gg",
        ] {
            assert!(registration(&event(other)).is_none());
        }
        assert!(registration(&event(host).replace("tunnel", "closed")).is_none());
        assert!(registration(&event(host).replace("https", "http")).is_none());
    }
}
