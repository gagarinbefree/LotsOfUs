/// Protected local preferences restricted to a device journal.
#[cfg(not(target_arch = "wasm32"))]
mod local;

/// Local encrypted text commits and interrupted-write recovery.
mod messages;
/// Reconcile a local signing journal with verified LOT history.
mod replay;
pub use messages::TextError;
pub use replay::{ChainState, JournalTip};
/// Protected device persistence without storing recovery material.
mod vault;
use crate::{Error, JournalId};
use bip39::{Language, Mnemonic};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use hkdf::Hkdf;
use hpke::{Kem, Serializable, kem::X25519HkdfSha256};
use sha2::Sha256;
pub use vault::VaultError;
use zeroize::Zeroizing;

/// Use the same key encapsulation suite for both message copies.
pub(crate) type Suite = X25519HkdfSha256;
/// Account key used to open historical message keys.
pub(crate) type ArchiveKey = <Suite as Kem>::PrivateKey;
/// Encoded size of a signed device binding.
pub(crate) const BINDING_LEN: usize = 129;
/// Separate device authorization from message signatures.
const BINDING_DOMAIN: &[u8] = b"LotsOfUs/device/v1";

/// Sensitive. Deliberately does not implement Debug, Display or Clone.
pub struct RecoveryPhrase(Zeroizing<String>);
/// Restrict phrase access to an explicit operation.
impl RecoveryPhrase {
    /// Return a borrowed view of the recovery words. Never log the returned text.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// Public account keys, obtained locally or from a verified device binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contact {
    account: [u8; 32],
    pub(crate) encryption: [u8; 32],
}
/// Read and validate public contact data.
impl Contact {
    /// Verify the public binding. The caller must still check the expected account ID.
    /// Return the contact authenticated by card `bytes`, or an error for invalid framing or binding.
    pub fn from_card(bytes: &[u8]) -> Result<Self, Error> {
        let (journal, binding) = bytes
            .split_first_chunk::<32>()
            .ok_or(Error::InvalidBinding)?;
        Self::from_binding(
            binding.try_into().map_err(|_| Error::InvalidBinding)?,
            *journal,
        )
    }

    /// Return the 32-byte account identifier shared by all devices of this contact.
    pub fn id(&self) -> [u8; 32] {
        self.account
    }

    /// Return the contact described by `bytes` only if its signature authorizes `journal`.
    pub(crate) fn from_binding(
        bytes: &[u8; BINDING_LEN],
        journal: JournalId,
    ) -> Result<Self, Error> {
        if bytes[0] != 1 {
            return Err(Error::InvalidBinding);
        }
        let mut account = [0; 32];
        account.copy_from_slice(&bytes[1..33]);
        let mut encryption = [0; 32];
        encryption.copy_from_slice(&bytes[33..65]);
        let public = VerifyingKey::from_bytes(&account).map_err(|_| Error::InvalidBinding)?;
        let signature = Signature::from_slice(&bytes[65..]).map_err(|_| Error::InvalidBinding)?;
        public
            .verify_strict(
                &[BINDING_DOMAIN, &bytes[..65], &journal].concat(),
                &signature,
            )
            .map_err(|_| Error::InvalidBinding)?;
        Ok(Self {
            account,
            encryption,
        })
    }
}

/// An authorized local journal and the keys needed to read the account history.
pub struct Device {
    pub(crate) signing: SigningKey,
    pub(crate) archive: ArchiveKey,
    contact: Contact,
    pub(crate) binding: [u8; BINDING_LEN],
    pub(crate) nickname: Option<String>,
    /// Last trusted number, timestamp and signed digest.
    pub(crate) tip: Option<JournalTip>,
    /// One encrypted, signed record awaiting durable append and acknowledgement.
    pending: Option<Vec<u8>>,
    /// Protected credential associated with this device, if explicitly saved.
    saved_slot: std::sync::Mutex<Option<String>>,
}

/// Return `N` bytes of system entropy in a zeroizing buffer, or an entropy error.
pub(crate) fn random<const N: usize>() -> Result<Zeroizing<[u8; N]>, Error> {
    let mut bytes = Zeroizing::new([0; N]);
    getrandom::fill(bytes.as_mut()).map_err(|_| Error::Randomness)?;
    Ok(bytes)
}

/// Enforce a nonempty trimmed name within the one-byte UTF-8 length limit.
/// Return a slice of `name` without surrounding whitespace, or `InvalidNickname` for an invalid byte count.
pub fn nickname(name: &str) -> Result<&str, Error> {
    let value = name.trim();
    if !(1..=255).contains(&value.len()) {
        return Err(Error::InvalidNickname);
    }
    Ok(value)
}

/// Create and recover accounts with an independent signing key per device.
impl Device {
    /// Return the encoded journal key and signed account binding for this device.
    pub fn contact_card(&self) -> [u8; 161] {
        let mut card = [0; 161];
        card[..32].copy_from_slice(&self.journal());
        card[32..].copy_from_slice(&self.binding);
        card
    }

    /// Validate `name` and return a fresh device and its only recovery phrase.
    /// Invalid input or entropy failure aborts registration.
    pub fn register(name: &str) -> Result<(Self, RecoveryPhrase), Error> {
        let name = nickname(name)?;
        let entropy = random::<32>()?;
        let words = Mnemonic::from_entropy(entropy.as_ref()).map_err(|_| Error::InvalidPhrase)?;
        let mut device = Self::derive(&words)?;
        device.nickname = Some(name.to_owned());
        Ok((device, RecoveryPhrase(Zeroizing::new(words.to_string()))))
    }

    /// Reading history only requires the phrase. Choose a display name before writing.
    /// Return a new device for the recovery phrase `words`, or an error for invalid words or unavailable entropy.
    pub fn recover(words: &str) -> Result<Self, Error> {
        if words.split_whitespace().count() != 24 {
            return Err(Error::InvalidPhrase);
        }
        let phrase = Mnemonic::parse_in_normalized(Language::English, words)
            .map_err(|_| Error::InvalidPhrase)?;
        Self::derive(&phrase)
    }

    /// Use parsed `words` to return a device with fresh journal keys. Propagate derivation and entropy errors.
    fn derive(words: &Mnemonic) -> Result<Self, Error> {
        let seed = Zeroizing::new(words.to_seed_normalized(""));
        let kdf = Hkdf::<Sha256>::new(Some(b"LotsOfUs/v1"), seed.as_ref());
        let mut secret = Zeroizing::new([0u8; 32]);
        kdf.expand(b"account", secret.as_mut())
            .map_err(|_| Error::InvalidPhrase)?;
        let root = SigningKey::from_bytes(&secret);
        kdf.expand(b"archive", secret.as_mut())
            .map_err(|_| Error::InvalidPhrase)?;
        let (archive, public) = Suite::derive_keypair(secret.as_ref());
        let contact = Contact {
            account: root.verifying_key().to_bytes(),
            encryption: public.to_bytes().into(),
        };
        let signing = SigningKey::from_bytes(&*random::<32>()?);
        let mut binding = [0u8; BINDING_LEN];
        binding[0] = 1;
        binding[1..33].copy_from_slice(&contact.account);
        binding[33..65].copy_from_slice(&contact.encryption);
        let proof = root.sign(
            &[
                BINDING_DOMAIN,
                &binding[..65],
                signing.verifying_key().as_bytes(),
            ]
            .concat(),
        );
        binding[65..].copy_from_slice(&proof.to_bytes());
        Ok(Self {
            signing,
            archive,
            contact,
            binding,
            nickname: None,
            tip: None,
            pending: None,
            saved_slot: Default::default(),
        })
    }

    /// Validate the name for future blocks without changing past messages.
    /// Replace the draft with trimmed `value` and return success, or leave it unchanged on validation failure.
    pub fn set_nickname(&mut self, value: &str) -> Result<(), Error> {
        self.nickname = Some(nickname(value)?.to_owned());
        Ok(())
    }
    /// Return the public identifier of this device's signing journal.
    pub fn journal(&self) -> JournalId {
        self.signing.verifying_key().to_bytes()
    }
    /// Return a copy of the public contact information for this account.
    pub fn contact(&self) -> Contact {
        self.contact
    }
}
