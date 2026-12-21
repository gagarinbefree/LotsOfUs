//! LOT v1 framing. A segment contains unmodified signed block-v2 records.
use super::ArchiveError;
use std::io::{Read, Write};

/// The file signature includes the segment version byte.
pub(super) const MAGIC: &[u8; 4] = b"LOT\x01";
/// A signed block has two bounded variable length fields.
const MAX: usize = 176 + 255 + 65535;
/// Bound startup memory and file size independently of the claimed record sizes.
pub(super) const CAP: u64 = 8 * 1024 * 1024;

/// UTC date derived only from a verified unsigned Unix timestamp.
/// Return the UTC date of Unix seconds `timestamp` or a calendar conversion error.
pub(super) fn day(timestamp: u32) -> Result<String, ArchiveError> {
    let dt = time::OffsetDateTime::from_unix_timestamp(i64::from(timestamp))
        .map_err(|_| ArchiveError::Corrupt)?;
    Ok(dt.date().to_string())
}

/// Result of scanning one bounded segment.
#[derive(PartialEq, Eq)]
pub(super) enum End {
    /// EOF immediately after a complete frame.
    Clean,
    /// An interrupted append left part of a header or record.
    Incomplete,
    /// Framing is invalid, so the next record cannot be located safely.
    Damaged,
}

/// Scan exactly `length` bytes of `source`, passing each complete payload and its
/// offset to `visit`. Reuse one bounded buffer. Return the final framing state,
/// propagating visitor failures and short reads within the declared file size.
pub(super) fn scan_reader(
    source: &mut impl Read,
    length: u64,
    mut visit: impl FnMut(usize, &[u8]) -> Result<(), ArchiveError>,
) -> Result<End, ArchiveError> {
    if length > CAP {
        return Err(ArchiveError::Corrupt);
    }
    let length = length as usize;
    let mut field = [0; 4];
    let header = &mut field[..length.min(MAGIC.len())];
    source.read_exact(header)?;
    if !MAGIC.starts_with(header) {
        return Err(ArchiveError::Unsupported);
    }
    if length < MAGIC.len() {
        return Ok(End::Incomplete);
    }
    let mut offset = MAGIC.len();
    let mut record = Vec::with_capacity(length.min(MAX));
    while offset < length {
        if length - offset < 4 {
            return Ok(End::Incomplete);
        }
        source.read_exact(&mut field)?;
        offset += 4;
        let size = u32::from_be_bytes(field) as usize;
        if !(494..=MAX).contains(&size) {
            return Ok(End::Damaged);
        }
        if size > length - offset {
            return Ok(End::Incomplete);
        }
        record.resize(size, 0);
        source.read_exact(&mut record)?;
        visit(offset, &record)?;
        offset += size;
    }
    Ok(End::Clean)
}

/// Write an optional header for a `fresh` stream and one verified `record` to `writer`.
/// Return after writing the complete frame or propagate a length or I/O error.
pub(super) fn write_frame(
    writer: &mut impl Write,
    fresh: bool,
    record: &[u8],
) -> Result<(), ArchiveError> {
    if fresh {
        writer.write_all(MAGIC)?;
    }
    let size = u32::try_from(record.len()).map_err(|_| ArchiveError::Corrupt)?;
    writer.write_all(&size.to_be_bytes())?;
    writer.write_all(record)?;
    Ok(())
}

/// Check the scanner's memory and I/O contract with small deterministic streams.
#[cfg(test)]
mod tests {
    use super::*;

    /// Stop at the first visitor error even when the file contains many more records.
    /// Return fixture errors and verify the source still holds the entire second frame.
    #[test]
    fn visits_before_reading_the_next_frame() -> Result<(), ArchiveError> {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, true, &[1; 494])?;
        write_frame(&mut bytes, false, &[2; MAX])?;
        let mut source = bytes.as_slice();
        let result = scan_reader(&mut source, bytes.len() as u64, |offset, record| {
            assert_eq!(offset, 8);
            assert_eq!(record, [1; 494]);
            Err(ArchiveError::Corrupt)
        });
        assert!(matches!(result, Err(ArchiveError::Corrupt)));
        assert_eq!(source.len(), MAX + 4);
        Ok(())
    }

    /// Check offsets and the maximum legal frame across variable lengths.
    /// Return framing errors or verify that the same allocation serves every frame.
    #[test]
    fn bounded_buffer_handles_alternating_sizes() -> Result<(), ArchiveError> {
        let mut bytes = Vec::new();
        for size in [494, MAX, 507] {
            let fresh = bytes.is_empty();
            write_frame(&mut bytes, fresh, &vec![7; size])?;
        }
        let mut offset = 8;
        let mut addresses = Vec::new();
        let mut source = bytes.as_slice();
        let length = bytes.len() as u64;
        let result = scan_reader(&mut source, length, |start, record| {
            assert_eq!(start, offset);
            assert!(record.iter().all(|&b| b == 7));
            addresses.push(record.as_ptr());
            offset += record.len() + 4;
            Ok(())
        });
        assert!(matches!(result, Ok(End::Clean)));
        assert!(source.is_empty());
        assert_eq!(offset, bytes.len() + 4);
        assert_eq!(addresses.len(), 3);
        assert!(addresses.windows(2).all(|pair| pair[0] == pair[1]));
        Ok(())
    }

    /// Reject a short read if a complete frame vanished after the size check.
    /// Return setup errors and require a physical I/O error instead of a torn tail.
    #[test]
    fn unexpected_short_read_is_not_a_stable_torn_tail() -> Result<(), ArchiveError> {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, true, &[1; 494])?;
        let first = bytes.len();
        write_frame(&mut bytes, false, &[2; 494])?;
        let mut source = &bytes[..first + 8];
        let mut visited = 0;
        let result = scan_reader(&mut source, bytes.len() as u64, |_, _| {
            visited += 1;
            Ok(())
        });
        assert_eq!(visited, 1);
        assert!(
            matches!(result, Err(ArchiveError::Io(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof)
        );
        Ok(())
    }
}
