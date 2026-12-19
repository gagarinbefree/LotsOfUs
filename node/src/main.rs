//! Local diagnostics, archive import and an explicit peer-to-peer mode.
/// Bounded libp2p streams.
mod codec;
/// Transport and live command loop.
mod network;
use lotsofus_core::{Archive, ArchiveError, Device, DiskArchive, Error, Insert, MemoryArchive};
use std::{io::Read, path::Path, process::ExitCode};

/// Describe available commands without exposing arguments.
const USAGE: &str = "Usage: lotsofus-node [--version | --self-test | --recovery-check | --archive-check DIR | --import-block DIR FILE | --serve DIR [--listen ADDRESS] [--peer ADDRESS]... [--mdns] [--history DAYS|all] | --help]";

/// Dispatch commands without logging file contents or account secrets.
/// Read process arguments and return an exit code indicating success, invalid usage or command failure.
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => println!("{USAGE}"),
        [arg] if arg == "--help" => println!("{USAGE}"),
        [arg] if arg == "--version" => println!("lotsofus-node {}", env!("CARGO_PKG_VERSION")),
        [arg] if arg == "--self-test" => {
            let mut archive = MemoryArchive::default();
            let id = [1; 32];
            if archive.insert(id, 1, b"example") != Insert::Stored
                || archive.newest(id, 1) != [b"example"]
            {
                eprintln!("memory archive: failed");
                return ExitCode::FAILURE;
            }
            println!("memory archive: ok");
        }
        [arg] if arg == "--recovery-check" => {
            if recovery_check().is_err() {
                eprintln!("offline recovery: failed");
                return ExitCode::FAILURE;
            }
            println!("offline recovery: ok");
        }
        [arg, root, options @ ..] if arg == "--serve" => {
            if network::serve(Path::new(root), options).is_err() {
                eprintln!("unable to run peer");
                return ExitCode::FAILURE;
            }
        }
        [arg, root] if arg == "--archive-check" => return archive_command(Path::new(root), None),
        [arg, root, file] if arg == "--import-block" => {
            return archive_command(Path::new(root), Some(Path::new(file)));
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

/// Verify access to both directions of a synthetic conversation after device loss.
/// Return success if both synthetic messages can be opened, otherwise propagate the recovery error.
fn recovery_check() -> Result<(), Error> {
    let (mut a, phrase) = Device::register("Alice")?;
    let (mut b, _) = Device::register("Bob")?;
    let first = a.send(&b.contact(), 1, b"out")?;
    let reply = b.send(&a.contact(), 2, b"in")?;
    let contact = a.contact();
    let journal = a.journal();
    drop((a, b));
    let restored = Device::recover(phrase.expose())?;
    if restored.contact() != contact
        || restored.journal() == journal
        || restored.open(&first)?.as_slice() != b"out"
        || restored.open(&reply)?.as_slice() != b"in"
    {
        return Err(Error::Authentication);
    }
    Ok(())
}

/// Report an explicit nonzero status on damaged archives, conflicts or I/O failures.
/// Return the process status for checking `root` or importing the optional record from `file`.
fn archive_command(root: &Path, file: Option<&Path>) -> ExitCode {
    match archive_operation(root, file) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Read at most one byte beyond the maximum signed message size.
/// Return signed bytes read from `input` or reject oversize or unreadable files.
fn read_block(input: &Path) -> Result<Vec<u8>, ArchiveError> {
    let mut bytes = Vec::new();
    std::fs::File::open(input)?
        .take(65967)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Process a bounded single-block import or rebuild the index with a summary.
/// Check the archive at `root` or import a supplied `file`. Return whether the operation passed,
/// or a validation or storage error.
fn archive_operation(root: &Path, file: Option<&Path>) -> Result<bool, ArchiveError> {
    if let Some(input) = file {
        let bytes = read_block(input)?;
        let meta = lotsofus_core::inspect(&bytes)?;
        let mut archive = DiskArchive::open(root)?;
        if u64::from(meta.timestamp) < archive.history_setting()?.cutoff(network::now()) {
            eprintln!("outside local history window");
            return Ok(false);
        }
        let result = archive.store(&bytes)?;
        println!(
            "{}",
            match result {
                Insert::Stored => "stored",
                Insert::Duplicate => "duplicate",
                Insert::Conflict => "conflict",
            }
        );
        return Ok(result != Insert::Conflict);
    }
    let archive = DiskArchive::open(root)?;
    let r = archive.report();
    println!(
        "indexed={} duplicates={} conflicts={} rejected={} incomplete={}",
        r.indexed, r.duplicates, r.conflicts, r.rejected, r.incomplete
    );
    Ok(r.conflicts == 0 && r.rejected == 0 && r.incomplete == 0)
}
