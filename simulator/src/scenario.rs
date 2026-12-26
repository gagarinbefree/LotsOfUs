//! Two isolated groups publish concurrently before attempting to repair a shared archive.
use crate::{
    Config, Failure,
    network::{Network, START},
};
use lotsofus_core::{DiskArchive, Insert, Retention, inspect, sync::Replica};
use std::collections::BTreeSet;

/// Stable signed inputs make byte comparisons reproducible without deterministic production keys.
/// Return the eight verified fixture records or an encoding, authentication or ordering error.
fn corpus() -> Result<Vec<Vec<u8>>, Failure> {
    let mut records = Vec::new();
    for line in include_str!("../fixtures/messages.hex").lines() {
        let (pairs, remainder) = line.as_bytes().as_chunks::<2>();
        if !remainder.is_empty() {
            return Err("odd fixture length".into());
        }
        let bytes = pairs
            .iter()
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair)?, 16).map_err(Failure::from))
            .collect::<Result<Vec<_>, Failure>>()?;
        let meta = inspect(&bytes)?;
        if meta.number != (records.len() % 4 + 1) as u64 {
            return Err("invalid journal order".into());
        }
        records.push(bytes);
    }
    if records.len() != 8 {
        return Err("expected two four-block journals".into());
    }
    Ok(records)
}

/// Both bridge endpoints retain all history. Other nodes exercise four different policies.
/// Return the policy for node `index` given the second hub `middle`, or a policy parse error.
fn policy(index: usize, middle: usize) -> Result<Retention, Failure> {
    if index == 0 || index == middle {
        return Ok(Retention::All);
    }
    Ok(["all", "1", "7", "30"][index % 4].parse()?)
}

/// Keep independent counters for omitted records, unexpected records and bridge leaks.
#[derive(Default)]
struct Difference {
    missing: usize,
    unexpected: usize,
    leaks: usize,
    actual: usize,
}

/// Compare every digest, not only cardinality. The oracle uses known ages at fixture midnight.
/// Compare `peers` against eligible fixture `blocks`. Return discrepancies or an inventory error.
fn compare(peers: &[Replica], blocks: &[Vec<u8>]) -> Result<Difference, Failure> {
    let mut result = Difference::default();
    let digests: Vec<_> = blocks.iter().map(|b| *blake3::hash(b).as_bytes()).collect();
    let ages = [40, 1, 0, 0, 10, 1, 0, 0];
    for (node, peer) in peers.iter().enumerate() {
        let selected = policy(node, peers.len() / 2)?;
        if peer.history() != selected {
            return Err("retention mismatch".into());
        }
        let expected: BTreeSet<_> = digests
            .iter()
            .zip(ages)
            .filter_map(|(&hash, age)| match selected {
                Retention::Days(n) if age >= n.get() => None,
                _ => Some(hash),
            })
            .collect();
        let reply = peer.answer(&[0])?;
        if reply.first() != Some(&2) || reply.len() != 1 + peer.count() * 76 {
            return Err("invalid inventory".into());
        }
        let mut actual = BTreeSet::new();
        for entry in reply[1..].as_chunks::<76>().0 {
            let hash: [u8; 32] = entry[44..].try_into()?;
            if !actual.insert(hash) {
                return Err("duplicate inventory hash".into());
            }
            let foreign = if node < peers.len() / 2 {
                &digests[4..]
            } else {
                &digests[..4]
            };
            result.leaks += usize::from(foreign.contains(&hash));
        }
        result.missing += expected.difference(&actual).count();
        result.unexpected += actual.difference(&expected).count();
        result.actual += actual.len();
    }
    Ok(result)
}

/// Publish one record per partition at the same virtual instant before delivering either.
/// Queue the entries at journal `position` from `blocks` through `net` for both groups of `peers`.
/// Return success after publication or a replica error.
fn burst(
    net: &mut Network,
    peers: &mut [Replica],
    blocks: &[Vec<u8>],
    position: usize,
) -> Result<(), Failure> {
    for (hub, index) in [(0, position), (peers.len() / 2, position + 4)] {
        if peers[hub].accept(&blocks[index], net.utc())? != Insert::Stored {
            return Err("publication failed".into());
        }
        if position > 0 {
            net.broadcast(hub, index);
        }
    }
    Ok(())
}

/// Check an out-of-band code on both sides of a partition using disposable accounts.
/// Require identical inventories on the selected `peers` before and after submission at `now`.
/// Return a fixed failure on disclosure, archive mutation or unexpected rejection.
fn check_invitation(peers: &mut [Replica], now: u64) -> Result<(), Failure> {
    use lotsofus_core::Device;
    let (issuer, _) = Device::register("Issuer")?;
    let (target, words) = Device::register("Reader")?;
    let replacement = Device::recover(words.expose())?;
    let (other, _) = Device::register("Other")?;
    let code = issuer.seal_invitation(&target.contact())?;
    if other.open_invitation(&code).is_ok() {
        return Err("unrelated reader".into());
    }
    let middle = peers.len() / 2;
    for (index, reader) in [(0, target), (middle, replacement)] {
        let peer = &mut peers[index];
        let before = peer.answer(&[0])?;
        if reader.open_invitation(&code)? != issuer.contact_card()
            || peer.accept(&code, now).is_ok()
            || peer.answer(&[0])? != before
        {
            return Err("invitation isolation".into());
        }
    }
    println!("invitation=checked copies=2 unrelated=refused inventory=unchanged");
    Ok(())
}

/// Exercise UTC expiry, partial connectivity, cross-partition recovery and bounded failure.
/// Run scenario `cfg` and resolve to whether all replicas converged, or return an invariant or I/O error.
pub(super) async fn run(cfg: Config) -> Result<bool, Failure> {
    let blocks = corpus()?;
    let root = tempfile::tempdir()?;
    let mut peers = Vec::with_capacity(cfg.nodes);
    for id in 0..cfg.nodes {
        let disk = DiskArchive::open(&root.path().join(id.to_string()))?;
        peers.push(Replica::resume(disk, Some(policy(id, cfg.nodes / 2)?), START)?.0);
    }
    let mut net = Network::new(cfg);
    println!("ms=0 event=partition groups=2");
    burst(&mut net, &mut peers, &blocks, 0)?;
    net.until(1000).await?;
    burst(&mut net, &mut peers, &blocks, 1)?;
    net.drain(&mut peers, &blocks).await?;
    net.until(2000).await?;
    net.outage();
    net.until(5000).await?;
    let mut removed = 0;
    for peer in &mut peers {
        if let Some(cleanup) = peer.rollover(net.utc())? {
            removed += cleanup.removed;
        }
    }
    println!("ms=5000 event=midnight removed={removed}");
    net.until(6000).await?;
    burst(&mut net, &mut peers, &blocks, 2)?;
    burst(&mut net, &mut peers, &blocks, 3)?;
    net.drain(&mut peers, &blocks).await?;
    net.until(7000).await?;
    net.round(&mut peers, &blocks).await?;
    check_invitation(&mut peers, net.utc())?;
    let isolated = compare(&peers, &blocks)?;
    println!(
        "phase=partition missing={} unexpected={} leaks={}",
        isolated.missing, isolated.unexpected, isolated.leaks
    );
    if isolated.leaks != 0 || isolated.unexpected != 0 || isolated.missing == 0 {
        return Err("partition violated".into());
    }
    net.until(10000).await?;
    net.reconnect();
    for round in 1..=cfg.rounds {
        net.until(round as u64 * 10000).await?;
        net.round(&mut peers, &blocks).await?;
        let diff = compare(&peers, &blocks)?;
        println!(
            "round={round} copies={} missing={} unexpected={}",
            diff.actual, diff.missing, diff.unexpected
        );
        if cfg.partition && diff.leaks != 0 {
            return Err("bridge leaked".into());
        }
        if diff.missing == 0 && diff.unexpected == 0 {
            net.report();
            println!("result=converged");
            return Ok(true);
        }
    }
    net.report();
    println!("result=diverged");
    Ok(false)
}
