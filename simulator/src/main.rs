//! Deterministic fault injection for the real LotsOfUs replication engine.
/// Ordered virtual packets and reproducible delivery decisions.
mod network;
/// Partition, history and recovery checks over disposable replicas.
mod scenario;

use std::process::ExitCode;

/// Preserve actionable diagnostics without dumping packets or user data.
type Failure = Box<dyn std::error::Error>;

/// All decisions affecting a replay are included in the run header.
#[derive(Clone, Copy)]
struct Config {
    nodes: usize,
    seed: u64,
    loss: u32,
    rounds: usize,
    partition: bool,
    trace: bool,
}

/// Parse a bounded workload before creating any archives.
impl Config {
    /// Keep a small deterministic scenario as the default developer smoke test.
    /// Return bounded settings parsed from CLI `args`, or none if any argument is invalid.
    fn parse(mut args: impl Iterator<Item = String>) -> Option<Self> {
        let mut cfg = Self {
            nodes: 10,
            seed: 42,
            loss: 20,
            rounds: 48,
            partition: false,
            trace: false,
        };
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--nodes" => cfg.nodes = args.next()?.parse().ok()?,
                "--seed" => cfg.seed = args.next()?.parse().ok()?,
                "--loss" => cfg.loss = args.next()?.parse().ok()?,
                "--rounds" => cfg.rounds = args.next()?.parse().ok()?,
                "--keep-partition" => cfg.partition = true,
                "--trace" => cfg.trace = true,
                _ => return None,
            }
        }
        ((10..=1000).contains(&cfg.nodes) && cfg.loss <= 100 && (1..=64).contains(&cfg.rounds))
            .then_some(cfg)
    }
}

/// Run on paused Tokio time so machine speed never decides packet ordering.
/// Parse process arguments and resolve to the status for convergence, divergence, usage or scenario failure.
#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() -> ExitCode {
    let Some(cfg) = Config::parse(std::env::args().skip(1)) else {
        eprintln!(
            "Usage: lotsofus-simulator [--nodes 10..1000] [--seed U64] [--loss 0..100] [--rounds 1..64] [--keep-partition] [--trace]"
        );
        return ExitCode::from(2);
    };
    println!(
        "scenario=1 nodes={} seed={} loss={} rounds={} keep_partition={} start_utc={}",
        cfg.nodes,
        cfg.seed,
        cfg.loss,
        cfg.rounds,
        cfg.partition,
        network::START
    );
    match scenario::run(cfg).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("simulation failed: {error}");
            ExitCode::from(3)
        }
    }
}
