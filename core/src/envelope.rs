use crate::{
    Contact, Device, Error,
    identity::{BINDING_LEN, Suite, random},
    wire,
};
use chacha20poly1305::{
    ChaCha20Poly1305, KeyInit,
    aead::{Aead, Payload},
};
use hpke::{
    Deserializable, Kem, OpModeR, OpModeS, Serializable, aead::ChaCha20Poly1305 as HpkeAead,
    kdf::HkdfSha256,
};
use rand_chacha::{ChaCha20Rng, rand_core::SeedableRng};
use zeroize::Zeroizing;

const WRAP: usize = 32 + 32 + 16;
const PREFIX: usize = BINDING_LEN + 2 * WRAP + 12;
const OVERHEAD: usize = PREFIX + 16;
const OUTGOING: &[u8] = b"LotsOfUs/out/v1";
const INCOMING: &[u8] = b"LotsOfUs/in/v1";

/// Authenticated public fields available before decryption.
pub struct Metadata<'a> {
    /// Account authorized to sign through this journal.
    pub sender: Contact,
    /// Account ID of the intended recipient.
    pub recipient: [u8; 32],
    /// Signing key for this device journal.
    pub journal: [u8; 32],
    /// One-based sequence number within the journal.
    pub number: u64,
    /// Public Unix time in seconds.
    pub timestamp: u32,
    /// Public name at the time of signing.
    pub nickname: &'a str,
    /// Digest of the preceding signed block or zero for the first block.
    pub previous: [u8; 32],
}

/// Validated binding and borrowed bytes needed for decryption.
struct Verified<'a> {
    meta: Metadata<'a>,
    header: &'a [u8],
    body: &'a [u8],
}

/// Authenticate the signed envelope and the embedded device binding.
/// Return borrowed verified fields from signed `bytes` or a record authentication error.
fn verify(bytes: &[u8]) -> Result<Verified<'_>, Error> {
    let parsed = wire::parse(bytes)?;
    if parsed.body.len() < OVERHEAD {
        return Err(Error::InvalidBlock);
    }
    let binding = parsed.body.first_chunk().ok_or(Error::InvalidBlock)?;
    let sender = Contact::from_binding(binding, parsed.journal)?;
    let meta = Metadata {
        sender,
        recipient: parsed.recipient,
        journal: parsed.journal,
        number: parsed.number,
        timestamp: parsed.timestamp,
        previous: parsed.previous,
        nickname: parsed.nickname,
    };
    Ok(Verified {
        meta,
        header: parsed.header,
        body: parsed.body,
    })
}

/// Verify device and account signatures without any decryption keys.
/// Return public metadata borrowed from `bytes` or an error if verification fails.
pub fn inspect(bytes: &[u8]) -> Result<Metadata<'_>, Error> {
    Ok(verify(bytes)?.meta)
}

/// Seal the content key for one role with the header as associated data.
/// Append to `body` the `key` sealed for contact `to` under domain `role` and associated data `aad`.
/// Consume randomness from `rng` and return success or the key wrapping error.
fn wrap(
    body: &mut Vec<u8>,
    to: &Contact,
    role: &[u8],
    key: &[u8],
    aad: &[u8],
    rng: &mut ChaCha20Rng,
) -> Result<(), Error> {
    let public =
        <Suite as Kem>::PublicKey::from_bytes(&to.encryption).map_err(|_| Error::InvalidBinding)?;
    let (enc, wrapped) = hpke::single_shot_seal::<HpkeAead, HkdfSha256, Suite, _>(
        &OpModeS::Base,
        &public,
        role,
        key,
        aad,
        rng,
    )
    .map_err(|_| Error::Authentication)?;
    body.extend_from_slice(&enc.to_bytes());
    body.extend(wrapped);
    Ok(())
}

/// Send and read individual authenticated messages.
impl Device {
    /// Emits one signed block. All fallible operations precede advancing the local tip.
    /// Encrypt `plaintext` for contact `to` at UTC seconds `time` and return the signed record.
    /// Return an error without advancing the sequence if validation or encryption fails.
    pub fn send(&mut self, to: &Contact, time: u32, plaintext: &[u8]) -> Result<Vec<u8>, Error> {
        let name = self.nickname.as_deref().ok_or(Error::InvalidNickname)?;
        let (last, prior_time, previous) = self.tip.unwrap_or_default();
        if time < prior_time {
            return Err(Error::Clock);
        }
        let number = last.checked_add(1).ok_or(Error::Exhausted)?;
        let size = plaintext
            .len()
            .checked_add(OVERHEAD)
            .ok_or(Error::TooLarge)?;
        let header = wire::header(&self.signing, number, time, previous, name, to.id(), size)?;
        let key = random::<32>()?;
        let nonce = random::<12>()?;
        let mut rng = ChaCha20Rng::from_seed(*random::<32>()?);
        let mut body = Vec::with_capacity(size);
        body.extend(self.binding);
        let aad = [header.as_slice(), &self.binding].concat();
        for (contact, role) in [(&self.contact(), OUTGOING), (to, INCOMING)] {
            wrap(&mut body, contact, role, key.as_ref(), &aad, &mut rng)?;
        }
        body.extend_from_slice(nonce.as_ref());
        let cipher = ChaCha20Poly1305::new((&*key).into());
        let content = cipher
            .encrypt(
                (&*nonce).into(),
                Payload {
                    msg: plaintext,
                    aad: &[header.as_slice(), &body].concat(),
                },
            )
            .map_err(|_| Error::Authentication)?;
        body.extend(content);
        let bytes = wire::sign(&self.signing, header, &body);
        self.tip = Some((number, time, *blake3::hash(&bytes).as_bytes()));
        Ok(bytes)
    }

    /// Open an individual record without replaying earlier messages.
    /// Return zeroizing plaintext for authenticated `bytes`, or fail when invalid or addressed to another account.
    pub fn open(&self, bytes: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        let Verified { meta, header, body } = verify(bytes)?;
        let (start, role) = if meta.sender == self.contact() {
            (BINDING_LEN, OUTGOING)
        } else if meta.recipient == self.contact().id() {
            (BINDING_LEN + WRAP, INCOMING)
        } else {
            return Err(Error::NotParticipant);
        };
        let enc = <Suite as Kem>::EncappedKey::from_bytes(&body[start..start + 32])
            .map_err(|_| Error::Authentication)?;
        let key = Zeroizing::new(
            hpke::single_shot_open::<HpkeAead, HkdfSha256, Suite>(
                &OpModeR::Base,
                &self.archive,
                &enc,
                role,
                &body[start + 32..start + WRAP],
                &[header, &body[..BINDING_LEN]].concat(),
            )
            .map_err(|_| Error::Authentication)?,
        );
        let cipher = ChaCha20Poly1305::new_from_slice(&key).map_err(|_| Error::Authentication)?;
        let nonce = chacha20poly1305::Nonce::from_slice(&body[PREFIX - 12..PREFIX]);
        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: &body[PREFIX..],
                    aad: &[header, &body[..PREFIX]].concat(),
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| Error::Authentication)
    }
}

/// Check authenticated payload failures independently of the outer signature.
#[cfg(test)]
mod tests {
    use super::*;

    /// Reject a forged binding or damaged ciphertext even with a valid device signature.
    /// Return success after the assertions or propagate the fixture or operation error.
    #[test]
    fn valid_outer_signature_cannot_mask_bad_content_or_binding() -> Result<(), Error> {
        let (mut a, _) = Device::register("Alice")?;
        let (b, _) = Device::register("Bob")?;
        let valid = a.send(&b.contact(), 1, b"test")?;
        let parsed = wire::parse(&valid)?;
        for (index, reason) in [
            (0, Error::InvalidBinding),
            (65, Error::InvalidBinding),
            (129, Error::Authentication),
            (209, Error::Authentication),
            (301, Error::Authentication),
        ] {
            let mut body = parsed.body.to_vec();
            body[index] ^= 1;
            let block = wire::sign(&a.signing, parsed.header.to_vec(), &body);
            assert_eq!(b.open(&block).err(), Some(reason));
        }
        let mut malformed = parsed.header.to_vec();
        let size = malformed.len();
        malformed[size - 2..].copy_from_slice(&0u16.to_be_bytes());
        let short = wire::sign(&a.signing, malformed, &[]);
        assert!(matches!(inspect(&short), Err(Error::InvalidBlock)));
        let mut noncanonical = valid;
        noncanonical[78] = b' ';
        assert!(matches!(
            inspect(&noncanonical),
            Err(Error::InvalidNickname)
        ));
        Ok(())
    }
}
