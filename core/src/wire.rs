use crate::{Error, JournalId, identity::nickname};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

/// Domain separator for signed version-two blocks.
const DOMAIN: &[u8] = b"LotsOfUs/block/v2";

/// Serialize the public header in canonical byte order.
/// Encode the journal of `key`, sequence `number`, UTC `time`, `previous` digest, sender `name` and
/// `recipient` account. Return header bytes or an error if body `length` exceeds the wire field.
pub(super) fn header(
    key: &SigningKey,
    number: u64,
    time: u32,
    previous: [u8; 32],
    name: &str,
    recipient: [u8; 32],
    length: usize,
) -> Result<Vec<u8>, Error> {
    let size = u16::try_from(length).map_err(|_| Error::TooLarge)?;
    let mut bytes = Vec::with_capacity(176 + name.len() + length);
    bytes.push(2);
    bytes.extend(key.verifying_key().to_bytes());
    bytes.extend(number.to_be_bytes());
    bytes.extend(time.to_be_bytes());
    bytes.extend(previous);
    bytes.push(u8::try_from(name.len()).map_err(|_| Error::InvalidNickname)?);
    bytes.extend(name.as_bytes());
    bytes.extend(recipient);
    bytes.extend(size.to_be_bytes());
    Ok(bytes)
}

/// Return `head` followed by `body` and the domain-separated signature made with `key`.
pub(super) fn sign(key: &SigningKey, mut head: Vec<u8>, body: &[u8]) -> Vec<u8> {
    head.extend_from_slice(body);
    let signature = key.sign(&[DOMAIN, &head].concat());
    head.extend(signature.to_bytes());
    head
}

/// Verified wire fields awaiting account binding validation.
pub(super) struct Parsed<'a> {
    /// Signing key for this device journal.
    pub journal: JournalId,
    /// One-based sequence number within the journal.
    pub number: u64,
    /// Public Unix time in seconds.
    pub timestamp: u32,
    /// Digest of the preceding signed block or zero for the first block.
    pub previous: [u8; 32],
    /// Public name at the time of signing.
    pub nickname: &'a str,
    /// Account ID of the intended recipient.
    pub recipient: [u8; 32],
    /// Original bytes used as associated data.
    pub header: &'a [u8],
    /// Encrypted message with its key envelopes and binding.
    pub body: &'a [u8],
}

/// Advance `input` by `N` bytes and return that borrowed prefix, or reject truncated input.
fn take<'a, const N: usize>(input: &mut &'a [u8]) -> Result<&'a [u8; N], Error> {
    let (field, rest) = input.split_first_chunk().ok_or(Error::InvalidBlock)?;
    *input = rest;
    Ok(field)
}

/// Validate the wire format, sequence constraints and device signature.
/// Return validated fields borrowed from `bytes` or an error on malformed or unauthenticated input.
pub(super) fn parse(bytes: &[u8]) -> Result<Parsed<'_>, Error> {
    let mut cursor = bytes;
    if take::<1>(&mut cursor)? != &[2] {
        return Err(Error::InvalidBlock);
    }
    let journal = *take(&mut cursor)?;
    let number = u64::from_be_bytes(*take(&mut cursor)?);
    let timestamp = u32::from_be_bytes(*take(&mut cursor)?);
    let previous = *take(&mut cursor)?;
    if number == 0 || (number == 1) != (previous == [0; 32]) {
        return Err(Error::InvalidBlock);
    }
    let length = usize::from(take::<1>(&mut cursor)?[0]);
    let (name, mut cursor) = cursor.split_at_checked(length).ok_or(Error::InvalidBlock)?;
    let name = std::str::from_utf8(name).map_err(|_| Error::InvalidNickname)?;
    if nickname(name)? != name {
        return Err(Error::InvalidNickname);
    }
    let recipient = *take(&mut cursor)?;
    let size = usize::from(u16::from_be_bytes(*take(&mut cursor)?));
    if cursor.len() != size + 64 {
        return Err(Error::InvalidBlock);
    }
    let header = &bytes[..bytes.len() - cursor.len()];
    let (body, signature) = cursor.split_at(size);
    let key = VerifyingKey::from_bytes(&journal).map_err(|_| Error::InvalidSignature)?;
    let sig = Signature::from_slice(signature).map_err(|_| Error::InvalidSignature)?;
    key.verify_strict(&[DOMAIN, header, body].concat(), &sig)
        .map_err(|_| Error::InvalidSignature)?;
    Ok(Parsed {
        journal,
        number,
        timestamp,
        previous,
        nickname: name,
        recipient,
        header,
        body,
    })
}

/// Check independent wire fixtures and malformed encodings.
#[cfg(test)]
mod tests {
    use super::*;
    use hex_literal::hex;

    /// Accept the independent Node.js signature and verify its decoded fields.
    /// Return success after the assertions or propagate the fixture or operation error.
    #[test]
    fn independent_node_crypto_fixture() -> Result<(), Error> {
        // Independent Node.js Ed25519 signature, fixed synthetic seed and opaque body.
        let expected = hex!(
            "02ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d2
2c00000000000000010102030400000000000000000000000000000000000000
0000000000000000000000000008d090d0bdd0bdd0b005050505050505050505
0505050505050505050505050505050505050505050500640909090909090909
0909090909090909090909090909090909090909090909090909090909090909
0909090909090909090909090909090909090909090909090909090909090909
0909090909090909090909090909090909090909090909090909090919503849
c3106cb1d6bae058db3a971c999652d0a01b913b1d3f191e161becd092749ac2
97b7febe90de19bd833e32b0c1f27605945c148205f90ba6075ed408"
        );
        let key = SigningKey::from_bytes(&[7; 32]);
        let head = header(&key, 1, 0x01020304, [0; 32], "Анна", [5; 32], 100)?;
        let bytes = sign(&key, head, &[9; 100]);
        assert_eq!(bytes.len(), 284);
        assert_eq!(bytes, expected);
        let parsed = parse(&expected)?;
        assert_eq!(parsed.nickname, "Анна");
        assert_eq!(parsed.body, [9; 100]);
        let mut changed = expected;
        changed[79] ^= 1;
        assert!(matches!(parse(&changed), Err(Error::InvalidSignature)));
        Ok(())
    }
    /// Fail closed on invalid declared lengths before returning borrowed data.
    /// Return success after the assertions or propagate the fixture or operation error.
    #[test]
    fn invalid_lengths_are_rejected_before_delivery() -> Result<(), Error> {
        let key = SigningKey::from_bytes(&[7; 32]);
        assert!(matches!(
            header(&key, 1, 1, [0; 32], &"x".repeat(256), [0; 32], 1),
            Err(Error::InvalidNickname)
        ));
        assert!(matches!(
            header(&key, 1, 1, [0; 32], "x", [0; 32], 65536),
            Err(Error::TooLarge)
        ));
        let head = header(&key, 1, 1, [0; 32], "x", [0; 32], 1)?;
        let mut bytes = sign(&key, head, &[1]);
        let mut wrong_version = bytes.clone();
        wrong_version[0] = 3;
        assert!(matches!(parse(&wrong_version), Err(Error::InvalidBlock)));
        let mut wrong_parent = bytes.clone();
        wrong_parent[45] = 1;
        assert!(matches!(parse(&wrong_parent), Err(Error::InvalidBlock)));
        let head = header(&key, 1, 1, [0; 32], " x", [0; 32], 1)?;
        assert!(matches!(
            parse(&sign(&key, head, &[1])),
            Err(Error::InvalidNickname)
        ));
        bytes.push(0);
        assert!(matches!(parse(&bytes), Err(Error::InvalidBlock)));
        bytes.pop();
        bytes[78] = 0xff;
        assert!(matches!(parse(&bytes), Err(Error::InvalidNickname)));
        bytes[77] = 255;
        assert!(matches!(parse(&bytes), Err(Error::InvalidBlock)));
        Ok(())
    }
}
