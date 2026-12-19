//! Regenerate the public signed corpus offline without exporting private keys or phrases.
use lotsofus_core::{Device, Error};

/// Emit two journals spanning a month boundary and a midnight, with two simultaneous bursts.
/// Write the synthetic records to stdout and return success or a device or encryption error.
fn main() -> Result<(), Error> {
    let (mut left, _) = Device::register("A")?;
    let (mut right, _) = Device::register("B")?;
    let midnight = 1_728_000_000u32;
    let a = left.contact();
    let b = right.contact();
    for (author, peer, age) in [(&mut left, b, 40), (&mut right, a, 10)] {
        for timestamp in [
            midnight - age * 86400,
            midnight - 4,
            midnight + 1,
            midnight + 1,
        ] {
            let record = author.send(&peer, timestamp, b"synthetic")?;
            for byte in record {
                print!("{byte:02x}");
            }
            println!();
        }
    }
    Ok(())
}
