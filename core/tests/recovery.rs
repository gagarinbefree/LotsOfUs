//! Recovery, identity and signed envelope acceptance tests.
use hex_literal::hex;
use lotsofus_core::{Device, Error, MemoryArchive, inspect};

/// Restore both message directions without the original device.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn offline_two_party_restore_after_device_loss() -> Result<(), Error> {
    let (mut a, words_a) = Device::register("  Анна ")?;
    let (mut b, words_b) = Device::register("Борис")?;
    assert_eq!(words_a.expose().split_whitespace().count(), 24);
    let (aid, bid) = (a.contact(), b.contact());
    let (aj, bj) = (a.journal(), b.journal());
    let mut relay = MemoryArchive::default();
    let first = a.send(&bid, 10, b"old")?;
    let outgoing = a.send(&bid, 11, b"synthetic outbound data")?;
    let incoming = b.send(&aid, 12, b"synthetic inbound data")?;
    let meta = inspect(&outgoing)?;
    assert_eq!(meta.nickname, "Анна");
    assert_eq!(meta.sender, aid);
    assert_eq!(meta.recipient, bid.id());
    assert_eq!(meta.journal, aj);
    assert_eq!(meta.number, 2);
    assert_eq!(meta.timestamp, 11);
    assert_eq!(meta.previous, *blake3::hash(&first).as_bytes());
    assert!(
        !outgoing
            .windows(23)
            .any(|s| s == b"synthetic outbound data")
    );
    relay.insert(aj, 2, &outgoing);
    relay.insert(bj, 1, &incoming);
    drop((a, b, first, outgoing, incoming));

    let ab = relay.newest(aj, 1)[0];
    let ba = relay.newest(bj, 1)[0];
    for (words, account, old_journal, peer) in
        [(&words_a, &aid, aj, &bid), (&words_b, &bid, bj, &aid)]
    {
        let mut phone = Device::recover(words.expose())?;
        assert_eq!(&phone.contact(), account);
        assert_ne!(phone.journal(), old_journal);
        assert!(phone.open(ab)?.as_slice() == b"synthetic outbound data");
        assert!(phone.open(ba)?.as_slice() == b"synthetic inbound data");
        assert!(matches!(
            phone.send(peer, 14, b"x"),
            Err(Error::InvalidNickname)
        ));
        phone.set_nickname("Новое устройство")?;
        let next = phone.send(peer, 14, b"x")?;
        assert_eq!(inspect(&next)?.number, 1);
        assert_eq!(inspect(&next)?.previous, [0; 32]);
        assert_eq!(inspect(&next)?.sender, *account);
    }
    let copy = Device::recover(words_a.expose())?;
    assert!(copy.open(ba)?.as_slice() == b"synthetic inbound data");
    let (other, _) = Device::register("Анна")?;
    assert_ne!(other.contact(), aid);
    assert!(matches!(other.open(ab), Err(Error::NotParticipant)));
    Ok(())
}

/// Check account stability while rotating device keys.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn known_bip39_entropy_has_stable_account_and_distinct_devices() -> Result<(), Error> {
    let mnemonic = bip39::Mnemonic::from_entropy(&[0; 32]).map_err(|_| Error::InvalidPhrase)?;
    let first = Device::recover(&mnemonic.to_string())?;
    let second = Device::recover(&mnemonic.to_string())?;
    assert_eq!(
        first.contact().id(),
        hex!("c01c3a231446010de8d050fdc1e22aeb5dfc7da45e1e0ed38bd908ced74ed45c")
    );
    assert_eq!(first.contact(), second.contact());
    assert_ne!(first.journal(), second.journal());
    Ok(())
}

/// Enforce nickname and recovery input constraints.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn rejects_empty_or_oversized_names_and_invalid_recovery() -> Result<(), Error> {
    for name in [" ", "\t\n", &"ю".repeat(128)] {
        assert!(matches!(
            Device::register(name),
            Err(Error::InvalidNickname)
        ));
    }
    let (mut phone, _) = Device::register(&format!("{}a", "ю".repeat(127)))?;
    assert_eq!(phone.set_nickname("  "), Err(Error::InvalidNickname));
    for words in [
        "",
        &"abandon ".repeat(24),
        &"unknown ".repeat(12),
        &"xx ".repeat(24),
    ] {
        assert!(matches!(Device::recover(words), Err(Error::InvalidPhrase)));
    }
    Ok(())
}

/// Reject edits without skipping a journal sequence after an error.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn modified_records_fail_and_failed_sends_do_not_consume_a_number() -> Result<(), Error> {
    let (mut a, _) = Device::register("Alice")?;
    let (b, _) = Device::register("Bob")?;
    assert!(matches!(
        a.send(&b.contact(), 1, &vec![0; 65536]),
        Err(Error::TooLarge)
    ));
    let packet = a.send(&b.contact(), 8, b"synthetic")?;
    assert_eq!(inspect(&packet)?.number, 1);
    assert!(matches!(a.send(&b.contact(), 7, b"x"), Err(Error::Clock)));
    for index in [0, 1, 40, 44, 45, 77, 78, 83, 115, packet.len() - 1] {
        let mut changed = packet.clone();
        changed[index] ^= 1;
        assert!(b.open(&changed).is_err());
    }
    for end in 0..packet.len() {
        assert!(inspect(&packet[..end]).is_err());
    }
    let packet2 = a.send(&b.contact(), 8, b"synthetic")?;
    assert_eq!(inspect(&packet2)?.number, 2);
    assert_ne!(packet2, packet);
    Ok(())
}

/// Verify the public card against its authorized journal.
/// Return success after the assertions or propagate the fixture or operation error.
#[test]
fn public_card_survives_transfer_and_is_bound_to_device() -> Result<(), Error> {
    let (a, _) = Device::register("A")?;
    let (mut b, _) = Device::register("B")?;
    let mut card = a.contact_card();
    assert_eq!(card.len(), 161);
    let imported = lotsofus_core::Contact::from_card(&card)?;
    assert_eq!(imported, a.contact());
    let data = vec![1; 65535 - 317];
    let last = b.send(&imported, 1, &data)?;
    assert!(a.open(&last)?.as_slice() == data);
    assert!(matches!(
        b.send(&imported, 2, &vec![0; 65535 - 316]),
        Err(Error::TooLarge)
    ));
    assert!(lotsofus_core::Contact::from_card(&card[..160]).is_err());
    card[0] ^= 1;
    assert!(lotsofus_core::Contact::from_card(&card).is_err());
    card[32] = 2;
    assert!(lotsofus_core::Contact::from_card(&card).is_err());
    Ok(())
}
