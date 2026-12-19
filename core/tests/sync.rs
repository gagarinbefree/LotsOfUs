//! Network-independent replication tests with real signed blocks and disposable files.
use lotsofus_core::{
    Device, DiskArchive, Insert,
    sync::{Pull, Replica},
};
use proptest::prelude::*;
use std::error::Error;

/// Pull an entire archive with a single outstanding query at a time.
/// Transfer missing records from `from` to `to` and return the number of queries or the exchange error.
fn exchange(from: &Replica, to: &mut Replica) -> Result<usize, Box<dyn Error>> {
    let mut pull = Pull::default();
    let mut query = Some(pull.request());
    let mut count = 0;
    while let Some(bytes) = query {
        count += 1;
        assert!(count < 100);
        query = pull.advance(&from.answer(&bytes)?, to, 100)?;
    }
    Ok(count)
}

/// Move backward across page boundaries, skip a known block and refuse invalid wire data.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn pages_are_bounded_and_newest_first() -> Result<(), Box<dyn Error>> {
    let left = tempfile::tempdir()?;
    let right = tempfile::tempdir()?;
    let (mut author, _) = Device::register("A")?;
    let mut source = Replica::new(DiskArchive::open(left.path())?);
    let mut dest = Replica::new(DiskArchive::open(right.path())?);
    let mut newest = Vec::new();
    for n in 1..=17 {
        newest = author.send(&author.contact(), n, b"example")?;
        assert_eq!(source.accept(&newest, 100)?, Insert::Stored);
        if n == 4 {
            dest.accept(&newest, 100)?;
        }
    }
    drop(source);
    let source = Replica::new(DiskArchive::open(left.path())?);
    let mut p = Pull::default();
    let page = source.answer(&p.request())?;
    assert_eq!(page.len(), 1 + 16 * 76);
    let get = p.advance(&page, &mut dest, 100)?.ok_or("missing request")?;
    let block = source.answer(&get)?;
    assert_eq!(block[1..], newest);
    assert_eq!(dest.answer(&get)?, [4]);
    assert!(p.advance(&[3, 0], &mut dest, 100).is_err());
    assert_eq!(exchange(&source, &mut dest)?, 18);
    assert_eq!(dest.count(), 17);
    assert_eq!(exchange(&source, &mut dest)?, 2);
    assert!(
        dest.accept(&author.send(&author.contact(), 5000, b"future")?, 100)
            .is_err()
    );
    assert_eq!(dest.count(), 17);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        failure_persistence: Some(Box::new(proptest::test_runner::FileFailurePersistence::WithSource("regressions"))),
        .. ProptestConfig::default()
    })]
    /// Unknown opcodes and invalid lengths must not advance a session or change the archive.
    /// Reject malformed candidate `bytes`. A failed assertion reports the minimized case to the test runner.
    #[test]
    fn malformed_packets_are_rejected(bytes in prop::collection::vec(any::<u8>(),0..120)) {
        let dir = tempfile::tempdir()?;
        let mut replica = Replica::new(DiskArchive::open(dir.path())?);
        if !matches!(bytes.len(),1|77) {
            prop_assert!(replica.answer(&bytes).is_err());
            prop_assert!(Pull::default().advance(&bytes,&mut replica,1).is_err());
        }
        prop_assert_eq!(replica.count(),0);
    }
}

/// Never let an implausible future entry prevent fetching valid older blocks in the same page.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn skip_future_inventory_and_validate_cursor() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut local = Replica::new(DiskArchive::open(dir.path())?);
    let mut page = vec![2];
    let mut key = [0u8; 76];
    key[11] = 1;
    key[..4].copy_from_slice(&401u32.to_be_bytes());
    page.extend(key);
    key[..4].copy_from_slice(&400u32.to_be_bytes());
    page.extend(key);
    let mut p = Pull::default();
    let next = p
        .advance(&page, &mut local, 100)?
        .ok_or("expected valid key")?;
    assert_eq!(&next[1..], key);
    assert!(p.advance(&[4], &mut local, 100)?.is_none());
    page.extend(key);
    assert!(Pull::default().advance(&page, &mut local, 100).is_err());
    assert!(
        Pull::default()
            .advance(&[2; 1 + 17 * 76], &mut local, 100)
            .is_err()
    );
    assert!(
        Pull::default()
            .advance(&[2; 1 + 76], &mut local, 100)
            .is_ok()
    );
    assert!(Pull::default().advance(&[4], &mut local, 100).is_err());
    assert!(local.answer(&[7]).is_err());
    Ok(())
}

/// A different, correctly signed block must not satisfy a request for another digest.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn rejects_substitution_and_skips_concurrent_imports() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let remote = tempfile::tempdir()?;
    let mut local = Replica::new(DiskArchive::open(dir.path())?);
    let mut source = Replica::new(DiskArchive::open(remote.path())?);
    let (mut owner, _) = Device::register("A")?;
    let first = owner.send(&owner.contact(), 1, b"one")?;
    let second = owner.send(&owner.contact(), 2, b"two")?;
    source.accept(&first, 1)?;
    source.accept(&second, 2)?;
    let mut pull = Pull::default();
    let page = source.answer(&[0])?;
    pull.advance(&page, &mut local, 2)?;
    let mut wrong = vec![3];
    wrong.extend(&first);
    assert!(pull.advance(&wrong, &mut local, 2).is_err());
    assert_eq!(local.count(), 0);
    let mut pull = Pull::default();
    let next = pull
        .advance(&page, &mut local, 2)?
        .ok_or("missing request")?;
    local.accept(&first, 2)?;
    assert!(
        pull.advance(&source.answer(&next)?, &mut local, 2)?
            .is_none()
    );
    assert_eq!(local.count(), 2);
    Ok(())
}
