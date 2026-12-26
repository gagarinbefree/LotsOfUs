//! Authenticate an introduction separately from messages, then seal it to one account.
use crate::{
    Contact, Device, Error,
    identity::{Suite, random},
};
use ed25519_dalek::{Signature, Signer, VerifyingKey};
use hpke::{
    Deserializable, Kem, OpModeR, OpModeS, Serializable, aead::ChaCha20Poly1305, kdf::HkdfSha256,
};
use rand_chacha::{ChaCha20Rng, rand_core::SeedableRng};
use zeroize::Zeroizing;

const INFO: &[u8] = b"LotsOfUs/invitation/v2";
const SIGN: &[u8] = b"LotsOfUs/invitation-sign/v2";

/// Return the signed bytes binding issuer bytes `card` to the intended account `recipient`.
fn proof(card: &[u8; 161], recipient: &[u8; 32]) -> Vec<u8> {
    [SIGN, recipient, card].concat()
}

/// Issue and inspect offline introductions without reading or advancing a journal.
impl Device {
    /// Encrypt this device's signed card for `recipient`. Return a fresh 273-byte envelope
    /// or fail on bad key material, randomness failure or encryption error.
    pub fn seal_invitation(&self, recipient: &Contact) -> Result<Vec<u8>, Error> {
        let public = <Suite as Kem>::PublicKey::from_bytes(&recipient.encryption)
            .map_err(|_| Error::InvalidBinding)?;
        let card = self.contact_card();
        let id = recipient.id();
        let signature = self.signing.sign(&proof(&card, &id));
        let plain = Zeroizing::new([card.as_slice(), &signature.to_bytes()].concat());
        let mut rng = ChaCha20Rng::from_seed(*random::<32>()?);
        let (enc, body) = hpke::single_shot_seal::<ChaCha20Poly1305, HkdfSha256, Suite, _>(
            &OpModeS::Base,
            &public,
            INFO,
            &plain,
            &id,
            &mut rng,
        )
        .map_err(|_| Error::Authentication)?;
        let mut out = enc.to_bytes().to_vec();
        out.extend(body);
        Ok(out)
    }

    /// Return the verified sender card from `packet` only for this account.
    /// Reject mismatched keys, framing, device credentials and proofs without a partial result.
    pub fn open_invitation(&self, packet: &[u8]) -> Result<[u8; 161], Error> {
        if packet.len() != 273 {
            return Err(Error::Authentication);
        }
        let id = self.contact().id();
        let enc = <Suite as Kem>::EncappedKey::from_bytes(&packet[..32])
            .map_err(|_| Error::Authentication)?;
        let plain = Zeroizing::new(
            hpke::single_shot_open::<ChaCha20Poly1305, HkdfSha256, Suite>(
                &OpModeR::Base,
                &self.archive,
                &enc,
                INFO,
                &packet[32..],
                &id,
            )
            .map_err(|_| Error::Authentication)?,
        );
        let (card, signature) = plain
            .split_first_chunk::<161>()
            .ok_or(Error::Authentication)?;
        Contact::from_card(card).map_err(|_| Error::Authentication)?;
        let key = VerifyingKey::from_bytes(card.first_chunk().ok_or(Error::Authentication)?)
            .map_err(|_| Error::Authentication)?;
        let sig = Signature::from_slice(signature).map_err(|_| Error::Authentication)?;
        key.verify_strict(&proof(card, &id), &sig)
            .map_err(|_| Error::Authentication)?;
        Ok(*card)
    }
}
