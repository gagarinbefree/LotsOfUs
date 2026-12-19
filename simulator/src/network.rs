//! A discrete-event transport. No OS sockets or wall-clock sleeps are used.
use crate::{Config, Failure};
use lotsofus_core::{
    Insert,
    sync::{Pull, Replica, SyncError},
};
use rand_chacha::{
    ChaCha8Rng,
    rand_core::{RngCore, SeedableRng},
};
use std::{collections::BTreeMap, time::Duration};
use tokio::time::{Instant, advance};

/// Five seconds before the fixed midnight in the signed fixture corpus.
pub(super) const START: u64 = 1_727_999_995;

/// Correlation numbers are local to the transport and never alter sync-v1 bytes.
#[derive(Clone)]
enum Packet {
    /// A signed announcement, indexed by its public fixture number.
    Live(usize),
    /// An actual Pull request with an opaque transport token.
    Query(u64, Vec<u8>),
    /// The matching Replica response.
    Reply(u64, Vec<u8>),
}

/// Provide deterministic metadata for traces without printing message contents.
impl Packet {
    /// Report a local identifier and a transport direction.
    /// Return a packet category and its trace identifier without disclosing payloads.
    fn label(&self) -> (&'static str, u64) {
        match self {
            Self::Live(n) => ("live", *n as u64),
            Self::Query(n, _) => ("query", *n),
            Self::Reply(n, _) => ("reply", *n),
        }
    }
}

/// An immutable packet crossing a directed link.
#[derive(Clone)]
struct Frame {
    from: usize,
    to: usize,
    packet: Packet,
}

/// Counts distinguish link failures, random loss and redundant deliveries.
#[derive(Default)]
struct Stats {
    sent: u64,
    lost: u64,
    offline: u64,
    duplicated: u64,
    reordered: u64,
    stale: u64,
    timeouts: usize,
    expired: u64,
    bytes: u64,
}

/// Own all scheduling state so two executions do not share randomness or clocks.
pub(super) struct Network {
    cfg: Config,
    rng: ChaCha8Rng,
    start: Instant,
    queue: BTreeMap<(u64, u64), Frame>,
    serial: u64,
    token: u64,
    requests: BTreeMap<u64, Pull>,
    latest: Vec<Option<usize>>,
    online: Vec<bool>,
    split: bool,
    stats: Stats,
}

/// Delay, lose and duplicate packets while leaving the production protocol unchanged.
impl Network {
    /// Begin with two mutually unreachable groups.
    /// Return an isolated event queue seeded by scenario options `cfg`.
    pub(super) fn new(cfg: Config) -> Self {
        Self {
            cfg,
            rng: ChaCha8Rng::seed_from_u64(cfg.seed),
            start: Instant::now(),
            queue: BTreeMap::new(),
            serial: 0,
            token: 0,
            requests: BTreeMap::new(),
            latest: vec![None; cfg.nodes],
            online: vec![true; cfg.nodes],
            split: true,
            stats: Stats::default(),
        }
    }

    /// Convert paused runtime ticks into the integer millisecond schedule.
    /// Return the elapsed virtual milliseconds since startup.
    fn millis(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// Supply the local UTC clock used for validation and retention.
    /// Return the fixture epoch plus elapsed whole seconds.
    pub(super) fn utc(&self) -> u64 {
        START + self.millis() / 1000
    }

    /// Move to an absolute deadline and reject accidental backwards time travel.
    /// Advance to absolute deadline `ms` and resolve successfully or fail if it precedes the current tick.
    pub(super) async fn until(&self, ms: u64) -> Result<(), Failure> {
        let delta = ms
            .checked_sub(self.millis())
            .ok_or("overlapping virtual rounds")?;
        if delta > 0 {
            advance(Duration::from_millis(delta)).await;
        }
        Ok(())
    }

    /// Emit only timing and transport metadata, including a tie breaker for equal deadlines.
    /// Print the `action` for packet `frame` with sequence `serial` and deadline `at` when tracing is enabled.
    fn trace(&self, action: &str, frame: &Frame, serial: u64, at: u64) {
        if self.cfg.trace {
            let (kind, id) = frame.packet.label();
            println!(
                "ms={} event={action} seq={serial} due={at} from={} to={} kind={kind} id={id}",
                self.millis(),
                frame.from,
                frame.to
            );
        }
    }

    /// Simultaneously disconnect a third of the leaves while retaining both archive hubs.
    /// Mark selected leaves offline in place and print the number affected.
    pub(super) fn outage(&mut self) {
        let middle = self.cfg.nodes / 2;
        for (i, online) in self.online.iter_mut().enumerate() {
            if i != middle && i % 3 == 1 {
                *online = false;
            }
        }
        println!(
            "ms={} event=offline nodes={}",
            self.millis(),
            self.online.iter().filter(|x| !**x).count()
        );
    }

    /// Restore the disconnected leaves and optionally leave the bridge cut for a negative control.
    /// Update reachability in place and emit the new connection state.
    pub(super) fn reconnect(&mut self) {
        self.online.fill(true);
        self.split = self.cfg.partition;
        println!(
            "ms={} event={}",
            self.millis(),
            if self.split { "rejoin-local" } else { "heal" }
        );
    }

    /// Check reachability at delivery time, including in-flight packets.
    /// Return whether a packet can travel from node `from` to node `to` at this instant.
    fn connected(&self, from: usize, to: usize) -> bool {
        let side = |node| node >= self.cfg.nodes / 2;
        self.online[from] && self.online[to] && (!self.split || side(from) == side(to))
    }

    /// Give every queued delivery a stable ordering even when two deadlines coincide.
    /// Enqueue `frame` for delivery after `delay` milliseconds and trace the scheduling `action`.
    fn schedule(&mut self, frame: Frame, delay: u64, action: &str) {
        self.serial += 1;
        let at = self.millis() + delay;
        self.trace(action, &frame, self.serial, at);
        self.queue.insert((at, self.serial), frame);
    }

    /// Apply seeded loss and jitter, with a slow first burst packet to force reordering.
    /// Subject `packet` from `from` to `to` to the configured faults and update the queue in place.
    fn send(&mut self, from: usize, to: usize, packet: Packet) {
        self.stats.sent += 1;
        let frame = Frame { from, to, packet };
        if self.rng.next_u32() % 100 < self.cfg.loss {
            self.stats.lost += 1;
            self.trace("lost", &frame, self.stats.sent, self.millis());
            return;
        }
        let slow = matches!(frame.packet, Packet::Live(2 | 6));
        let delay = 5 + u64::from(self.rng.next_u32() % 60) + if slow { 90 } else { 0 };
        if self.rng.next_u32().is_multiple_of(5) {
            self.stats.duplicated += 1;
            self.schedule(frame.clone(), delay + 7, "duplicate");
        }
        self.schedule(frame, delay, "queued");
    }

    /// Fan out a live record inside its group and attempt to reach the cut bridge.
    /// Send the record at corpus index `fixture` from `hub` and update the queue in place.
    pub(super) fn broadcast(&mut self, hub: usize, fixture: usize) {
        let middle = self.cfg.nodes / 2;
        for node in 0..self.cfg.nodes {
            if node != hub && ((node < middle) == (hub < middle) || node == 0 || node == middle) {
                self.send(hub, node, Packet::Live(fixture));
            }
        }
    }

    /// Retain the state machine only until its exact response arrives or the round times out.
    /// Queue `query` from `client` to `source` and retain `pull` for reply processing.
    fn request(&mut self, client: usize, source: usize, pull: Pull, query: Vec<u8>) {
        self.token += 1;
        self.requests.insert(self.token, pull);
        self.send(client, source, Packet::Query(self.token, query));
    }

    /// Run one repair attempt per leaf and two independent directions across the bridge.
    /// Start repair attempts on `peers` using fixture `blocks`. Resolve after delivery or return a transport error.
    pub(super) async fn round(
        &mut self,
        peers: &mut [Replica],
        blocks: &[Vec<u8>],
    ) -> Result<(), Failure> {
        let middle = self.cfg.nodes / 2;
        for client in 0..peers.len() {
            let source = match client {
                0 => middle,
                n if n == middle => 0,
                n if n < middle => 0,
                _ => middle,
            };
            let pull = Pull::default();
            let bytes = pull.request();
            self.request(client, source, pull, bytes);
        }
        self.drain(peers, blocks).await?;
        self.stats.timeouts += self.requests.len();
        self.requests.clear();
        Ok(())
    }

    /// Process all scheduled packets, including new replies, strictly in simulated time.
    /// Deliver pending frames to `peers`, reading publications from `blocks`. Resolve on an empty queue or return a processing error.
    pub(super) async fn drain(
        &mut self,
        peers: &mut [Replica],
        blocks: &[Vec<u8>],
    ) -> Result<(), Failure> {
        while let Some(((at, seq), frame)) = self.queue.pop_first() {
            self.until(at).await?;
            let Frame { from, to, .. } = frame;
            if !self.connected(from, to) {
                self.stats.offline += 1;
                self.trace("blocked", &frame, seq, at);
                continue;
            }
            self.trace("deliver", &frame, seq, at);
            match frame.packet {
                Packet::Live(index) => {
                    if self.latest[to].is_some_and(|last| last > index) {
                        self.stats.reordered += 1;
                        self.trace("reordered", &frame, seq, at);
                    }
                    self.latest[to] = Some(self.latest[to].unwrap_or(index).max(index));
                    self.stats.bytes += blocks[index].len() as u64;
                    match peers[to].accept(&blocks[index], self.utc()) {
                        Ok(Insert::Stored | Insert::Duplicate) => {}
                        Err(SyncError::Expired) => self.stats.expired += 1,
                        _ => return Err("unexpected live block rejection".into()),
                    }
                }
                Packet::Query(id, bytes) => {
                    self.stats.bytes += bytes.len() as u64;
                    let reply = peers[to].answer(&bytes)?;
                    self.send(to, from, Packet::Reply(id, reply));
                }
                Packet::Reply(id, bytes) => {
                    self.stats.bytes += bytes.len() as u64;
                    let Some(mut pull) = self.requests.remove(&id) else {
                        self.stats.stale += 1;
                        continue;
                    };
                    if let Some(next) = pull.advance(&bytes, &mut peers[to], self.utc())? {
                        self.request(to, from, pull, next);
                    }
                }
            }
        }
        Ok(())
    }

    /// Report delivered application bytes without counting transport framing.
    /// Write diagnostic counters to stdout without returning packet data.
    pub(super) fn report(&self) {
        let s = &self.stats;
        println!(
            "virtual_ms={} sent={} lost={} blocked={} duplicated={} reordered={} stale={} timeouts={} expired={} bytes={}",
            self.millis(),
            s.sent,
            s.lost,
            s.offline,
            s.duplicated,
            s.reordered,
            s.stale,
            s.timeouts,
            s.expired,
            s.bytes
        );
    }
}
