# ADR 0004. Offline messages

Accepted for the 0.2.0 test prototype. Extends [recovery](0002-recovery.md) and [independent clients](0003-independent-clients.md).

## Problem and alternatives

A new client must open any available record, including outgoing messages. Encrypting the message key only for the recipient prevents the sender from recovering a sent copy. Keeping two complete ciphertexts doubles payload storage. Store one ciphertext with two protected copies of the key.

## Decision

The account signing public key serves as its identifier. Derive separate signing and encryption keys from one BIP39 mnemonic. The account certifies its device key and public encryption key. Each record includes the binding so a partial history can be verified.

Field M uses HPKE Base mode and ChaCha20-Poly1305. The device signs the outer record with Ed25519. The [profile](../CLIENTS.md) defines fields and byte labels. Two implementations and public vectors exercise the boundaries.

## Consequences

M adds 317 bytes. A block takes 493 bytes plus nickname and plaintext bytes. Exchange works offline. Trusted contact acquisition, local key storage, revocation and network distribution require further work. Phrase holders can read history. Interoperability tests cannot establish cryptographic security.
