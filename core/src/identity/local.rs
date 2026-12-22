//! Authenticated device-local preferences, separate from the message protocol.
use super::{Device, Error, Hkdf, Sha256, Zeroizing, random};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};

/// Keep per-device state inaccessible to peers and other recovered devices.
impl Device {
    /// Return the local preference cipher or a fixed key derivation error.
    fn local_cipher(&self) -> Result<XChaCha20Poly1305, Error> {
        let secret = Zeroizing::new(self.signing.to_bytes());
        let mut key = Zeroizing::new([0u8; 32]);
        Hkdf::<Sha256>::new(None, secret.as_ref())
            .expand(b"LotsOfUs/local-preferences/v1", key.as_mut())
            .map_err(|_| Error::Authentication)?;
        Ok(XChaCha20Poly1305::new((&*key).into()))
    }

    /// Encrypt local `bytes` bound to `purpose` with a fresh nonce.
    /// Return nonce and ciphertext together or an entropy or authentication error.
    pub fn seal_local(&self, purpose: &[u8], bytes: &[u8]) -> Result<Vec<u8>, Error> {
        let nonce = random::<24>()?;
        let mut data = nonce.to_vec();
        let ciphertext = self
            .local_cipher()?
            .encrypt(
                XNonce::from_slice(nonce.as_ref()),
                Payload {
                    msg: bytes,
                    aad: purpose,
                },
            )
            .map_err(|_| Error::Authentication)?;
        data.extend_from_slice(&ciphertext);
        Ok(data)
    }

    /// Authenticate `data` for this device and `purpose`. Return a wiping plaintext
    /// buffer or a fixed error on invalid framing, tampering or a mismatched key.
    pub fn open_local(&self, purpose: &[u8], data: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        let (nonce, ciphertext) = data.split_at_checked(24).ok_or(Error::Authentication)?;
        self.local_cipher()?
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad: purpose,
                },
            )
            .map(Zeroizing::new)
            .map_err(|_| Error::Authentication)
    }
}
