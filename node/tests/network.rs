//! Exercise actual local libp2p listeners in separate operating system processes.
use lotsofus_core::{Archive, Device, DiskArchive};
use std::{
    error::Error,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

/// Own a process and collect its public events without blocking the test indefinitely.
struct Peer {
    child: Child,
    events: Receiver<String>,
    address: String,
}

/// Control only the child processes created for this test.
impl Peer {
    /// Start a temporary listener and wait until the system has assigned its port.
    /// Use archive `dir` and address `listen` and return a ready process or startup error.
    fn start(dir: &Path, listen: &str) -> Result<Self, Box<dyn Error>> {
        Self::configured(dir, listen, &[])
    }

    /// Supply explicit bootstrap parameters to the child process.
    /// Return a child using archive `dir`, address `listen` and extra CLI `options`, or a startup error.
    fn configured(dir: &Path, listen: &str, options: &[&str]) -> Result<Self, Box<dyn Error>> {
        Self::launch("--serve", dir, listen, options)
    }

    /// Start `mode` in `dir`, binding `listen` with additional `options`.
    /// Return the child after it publishes its first local address.
    fn launch(
        mode: &str,
        dir: &Path,
        listen: &str,
        options: &[&str],
    ) -> Result<Self, Box<dyn Error>> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
            .arg(mode)
            .arg(dir)
            .args(["--listen", listen])
            .args(options)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let out = child.stdout.take().ok_or("missing output")?;
        let (sender, events) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut peer = Self {
            child,
            events,
            address: String::new(),
        };
        peer.address = peer.until("listening ")?;
        assert!(peer.address.contains("/p2p/"));
        Ok(peer)
    }

    /// Wait for a public event, ignoring unrelated network transitions.
    /// Return the next line suffix after `prefix`, or fail if the channel closes or times out.
    fn until(&self, prefix: &str) -> Result<String, Box<dyn Error>> {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let line = self
                .events
                .recv_timeout(end.saturating_duration_since(Instant::now()))
                .map_err(|err| format!("waiting for {prefix}: {err}"))?;
            if let Some(value) = line.strip_prefix(prefix) {
                return Ok(value.to_owned());
            }
        }
    }

    /// Pass a single local command to the node without a shell.
    /// Send `command` to the child and return the stdin write result.
    fn command(&mut self, command: &str) -> Result<(), Box<dyn Error>> {
        writeln!(
            self.child.stdin.as_mut().ok_or("missing input")?,
            "{command}"
        )?;
        Ok(())
    }

    /// Connect isolated groups by the address published by a running peer.
    /// Connect to `peer` and return success after confirmation, or a command or timeout error.
    fn dial(&mut self, peer: &Self) -> Result<(), Box<dyn Error>> {
        self.command(&format!("dial {}", peer.address))?;
        self.until("connected")?;
        Ok(())
    }

    /// Have the node close the archive before inspecting the files.
    /// Consume the test peer and return success after clean shutdown or a process error.
    fn stop(mut self) -> Result<(), Box<dyn Error>> {
        self.command("quit")?;
        self.until("stopped")?;
        assert!(self.child.wait()?.success());
        Ok(())
    }
}

/// Reap the child even if a test assertion fails.
impl Drop for Peer {
    /// Terminate only this test's child if it has not already exited.
    /// Terminate and reap a remaining child without returning a result.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Poll `worker` for one complete reservation without exposing endpoint data.
/// Return the circuit or fail after two maintenance periods.
fn reservation(
    worker: &lotsofus_node::network::embedded::Network,
) -> Result<String, Box<dyn Error>> {
    for _ in 0..440 {
        if let Some(addr) = worker
            .status()
            .map_err(|_| "status")?
            .addresses
            .into_iter()
            .find(|a| a.contains("/p2p-circuit/"))
        {
            return Ok(addr);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("reservation timeout".into())
}

/// Validate both transport pins and resume a failed reservation automatically.
/// Return after a genuine circuit, preserving the local listener across downtime.
#[test]
fn circuit_retries() -> Result<(), Box<dyn Error>> {
    use lotsofus_core::sync::Replica;
    use lotsofus_node::network::embedded::Network;
    use std::sync::{Arc, Mutex};
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("relay");
    let server = Peer::launch("--relay", &root, "/ip4/127.0.0.1/tcp/0", &[])?;
    let address = server.address.clone();
    let bind = address.split_once("/p2p/").ok_or("missing pin")?.0;
    server.stop()?;
    let one = Arc::new(Mutex::new(Replica::new(DiskArchive::open(
        &temp.path().join("one"),
    )?)));
    let two = Arc::new(Mutex::new(Replica::new(DiskArchive::open(
        &temp.path().join("two"),
    )?)));
    let receiver = Network::relay(one, None, &address).map_err(|_| "receiver")?;
    std::thread::sleep(Duration::from_millis(600));
    let server = Peer::launch("--relay", &root, bind, &[])?;
    assert_eq!(server.address, address);
    let route = reservation(&receiver)?;
    let sender = Network::relay(two, None, &address).map_err(|_| "sender")?;
    reservation(&sender)?;
    assert!(sender.dial(&format!("{route}/p2p-circuit"), true).is_err());
    let wrong = route.replacen("/tcp/", "/tcp/1/p2p/", 1);
    assert!(sender.dial(&wrong, false).is_err());
    sender.dial(&route, true).map_err(|_| "dial")?;
    server.until("circuit")?;
    server.stop()?;
    for _ in 0..100 {
        if !receiver
            .status()
            .map_err(|_| "status")?
            .addresses
            .iter()
            .any(|a| a.contains("/p2p-circuit/"))
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        receiver
            .status()
            .map_err(|_| "status")?
            .addresses
            .iter()
            .all(|a| !a.contains("/p2p-circuit/"))
    );
    let restarted = Peer::launch("--relay", &root, bind, &[])?;
    assert_eq!(reservation(&receiver)?, route);
    restarted.stop()?;
    assert!(receiver.status().map_err(|_| "stopped")?.running);
    Ok(())
}

/// Require a stable transport ID, automatic bootstrap and fail-closed key loading.
/// Return after two independent launches of a disposable configured node.
#[test]
fn configured_restart() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let bind = "/ip4/127.0.0.1/tcp/0";
    let seed = Peer::start(&dir.path().join("seed"), bind)?;
    let root = dir.path().join("replica");
    let file = dir.path().join("node.conf");
    std::fs::write(&file, format!("history=7\npeer={}\n", seed.address))?;
    let options = ["--config", file.to_str().ok_or("config")?];
    let mut ids = Vec::new();
    for _ in 0..2 {
        let mut node = Peer::configured(&root, bind, &options)?;
        node.until("synced")?;
        node.command("stats")?;
        node.until("peers=1 indexed=0 history=7")?;
        ids.push(node.address.rsplit('/').next().ok_or("id")?.to_owned());
        node.stop()?;
    }
    assert_eq!(ids[0], ids[1]);
    let key = root.join("transport.key");
    std::fs::write(&key, b"broken")?;
    assert!(Peer::configured(&root, bind, &options).is_err());
    assert_eq!(std::fs::read(key)?, b"broken");
    std::fs::write(file.as_path(), "unknown=yes")?;
    assert!(Peer::configured(&dir.path().join("bad"), bind, &options).is_err());
    seed.stop()
}

/// Partition a recipient, fill a middle gap via a relay and merge the independent reply.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn three_processes_recover_without_the_sender() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    let c = dir.path().join("c");
    let tcp = "/ip4/127.0.0.1/tcp/0";
    let (mut author, _) = Device::register("A")?;
    let (mut receiver, phrase) = Device::register("B")?;
    let first = author.send(&receiver.contact(), 1, b"one")?;
    let second = author.send(&receiver.contact(), 2, b"two")?;
    let third = author.send(&receiver.contact(), 3, b"three")?;
    let fourth = author.send(&receiver.contact(), 4, b"four")?;
    let reply = receiver.send(&author.contact(), 5, b"reply")?;
    let input = dir.path().join("live block.bin");
    std::fs::write(&input, &fourth)?;
    let mut origin = DiskArchive::open(&a)?;
    for block in [&first, &second, &third] {
        origin.store(block)?;
    }
    drop(origin);
    let mut isolated = DiskArchive::open(&b)?;
    for block in [&first, &third, &reply] {
        isolated.store(block)?;
    }
    drop(isolated);
    let mut alice = Peer::start(&a, tcp)?;
    let mut bob = Peer::start(&b, tcp)?;
    let mut relay = Peer::start(&c, tcp)?;
    relay.dial(&alice)?;
    relay.until("indexed=3")?;
    alice.command(&format!("import {}", input.display()))?;
    relay.until("indexed=4")?;
    alice.stop()?;
    bob.dial(&relay)?;
    bob.until("indexed=5")?;
    relay.until("indexed=5")?;
    bob.stop()?;
    relay.stop()?;
    let journal = receiver.journal();
    drop(receiver);
    let recovered = Device::recover(phrase.expose())?;
    for root in [&b, &c] {
        let archive = DiskArchive::open(root)?;
        assert_eq!(archive.report().indexed, 5);
        assert_eq!(archive.report().duplicates, 0);
        let rows = archive.range(author.journal(), 1..=4, 4)?;
        assert_eq!(
            rows,
            [fourth.clone(), third.clone(), second.clone(), first.clone()]
        );
        assert!(recovered.open(&rows[2])?.as_slice() == b"two");
        assert_eq!(
            archive.range(journal, 1..=1, 1)?,
            std::slice::from_ref(&reply)
        );
    }
    Ok(())
}

/// Receive a real GossipSub message over a QUIC connection without waiting for repair.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn live_gossip_over_quic() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let (mut owner, _) = Device::register("local")?;
    let first = owner.send(&owner.contact(), 1, b"public fixture")?;
    let file = dir.path().join("input.bin");
    std::fs::write(&file, &first)?;
    let address = "/ip4/127.0.0.1/udp/0/quic-v1";
    let mut source = Peer::start(&dir.path().join("source"), address)?;
    let copy = dir.path().join("copy");
    let mut receiver = Peer::configured(&copy, address, &["--peer", &source.address])?;
    source.until("subscribed")?;
    source.command(&format!("import {}", file.display()))?;
    receiver.until("live")?;
    receiver.command("status")?;
    receiver.until("indexed=1")?;
    source.command(&format!("import {}", file.display()))?;
    source.until("duplicate")?;
    source.stop()?;
    receiver.stop()?;
    assert_eq!(
        DiskArchive::open(&copy)?.range(owner.journal(), 1..=1, 1)?,
        [first]
    );
    Ok(())
}

/// Reject unpinned addresses and options instead of silently publishing a service.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn invalid_options_do_not_create_an_archive() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("unopened");
    for options in [
        vec!["--peer", "/ip4/127.0.0.1/tcp/1"],
        vec!["--listen"],
        vec!["--bad-option"],
        vec!["--history", "0"],
        vec!["--history", "-1"],
        vec!["--history"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
            .arg("--serve")
            .arg(&root)
            .args(options)
            .output()?;
        assert!(!result.status.success());
        assert!(!root.exists());
    }
    Ok(())
}

/// Change local history depth on a running receiver and reconnect with the saved choice.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn history_changes_live_and_survives_restart() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let full = dir.path().join("archive");
    let limited = dir.path().join("reader");
    let (mut owner, _) = Device::register("A")?;
    let now = u32::try_from(std::time::UNIX_EPOCH.elapsed()?.as_secs())?;
    let mut store = DiskArchive::open(&full)?;
    let mut oldest = Vec::new();
    for age in [60, 14, 2] {
        let record = owner.send(&owner.contact(), now - age * 86400, b"fixture")?;
        if age == 60 {
            oldest = record.clone();
        }
        store.store(&record)?;
    }
    drop(store);
    let bind = "/ip4/127.0.0.1/tcp/0";
    let origin = Peer::start(&full, bind)?;
    let mut reader = Peer::configured(
        &limited,
        bind,
        &["--history", "7", "--peer", &origin.address],
    )?;
    reader.until("indexed=1")?;
    reader.command("history 30")?;
    reader.until("indexed=2")?;
    reader.command("history all")?;
    reader.until("indexed=3")?;
    reader.command("history 7")?;
    reader.until("history=7 removed=2")?;
    reader.stop()?;
    let oldfile = dir.path().join("old.bin");
    std::fs::write(&oldfile, &oldest)?;
    let rejected = Command::new(env!("CARGO_BIN_EXE_lotsofus-node"))
        .arg("--import-block")
        .arg(&limited)
        .arg(&oldfile)
        .output()?;
    assert!(!rejected.status.success());
    let mut restarted = Peer::configured(&limited, bind, &["--peer", &origin.address])?;
    restarted.until("synced")?;
    restarted.command("history")?;
    restarted.until("history=7")?;
    restarted.stop()?;
    origin.stop()?;
    assert_eq!(DiskArchive::open(&limited)?.report().indexed, 1);
    let source = DiskArchive::open(&full)?;
    assert_eq!(source.report().indexed, 3);
    assert_eq!(source.range(owner.journal(), 1..=1, 1)?, [oldest]);
    Ok(())
}
