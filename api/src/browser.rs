//! Typed WebAssembly bindings to the public API. Only disposable sessions are supported.
use crate::{
    client_json::{message, peer},
    v1::{self, PortableSession},
};
use serde_json::{Value, json};
use wasm_bindgen::prelude::wasm_bindgen;

/// Return the Client API version independently of the application shell.
#[wasm_bindgen]
pub fn version() -> String {
    v1::VERSION.to_owned()
}

/// Validate `input` and return a JSON nickname preview without creating an account.
#[wasm_bindgen]
pub fn preview(input: &str) -> String {
    let checked = v1::preview(input);
    json!({"name": checked.name, "tooLong": checked.too_long}).to_string()
}

/// Return the verified public nickname from signed `bytes` or a fixed authentication failure.
#[wasm_bindgen]
pub fn verified_nickname(bytes: &[u8]) -> Result<String, String> {
    v1::verified_nickname(bytes)
        .map(str::to_owned)
        .map_err(|_| "INVALID_BLOCK".to_owned())
}

/// One opaque browser handle. Release it explicitly with the generated JavaScript free method.
#[wasm_bindgen]
pub struct BrowserSession(PortableSession);

/// Convert only transport values. Keep all account and message rules in the public API.
#[wasm_bindgen]
impl BrowserSession {
    /// Return a fresh pending account for `name` or a public registration failure.
    pub fn register(name: &str) -> Result<BrowserSession, String> {
        Ok(Self(PortableSession::register(name)?))
    }

    /// Consume `words` and return a fresh journal, or reject an invalid phrase without fallback.
    pub fn restore(words: String) -> Result<BrowserSession, String> {
        Ok(Self(PortableSession::restore(words)?))
    }

    /// Return this participant's public account ID.
    pub fn account_id(&self) -> String {
        self.0.account_id()
    }

    /// Return this tab's public signing key.
    pub fn journal_id(&self) -> String {
        self.0.journal_id()
    }

    /// Return the pending backup for immediate display or report that it is unavailable.
    pub fn reveal(&self) -> Result<String, String> {
        Ok(self.0.reveal()?.to_owned())
    }

    /// Consume the pending phrase and return the public ID once, rejecting subsequent calls.
    pub fn confirm(&mut self) -> Result<String, String> {
        Ok(self.0.confirm()?)
    }

    /// Return a signed contact card for intentional sharing.
    pub fn card(&self) -> String {
        self.0.card()
    }

    /// Verify `card`, retaining it in memory only on `save`. Return its account ID or a fixed error.
    pub fn verify(&mut self, card: &str, save: bool) -> Result<String, String> {
        Ok(self.0.verify(card, save)?)
    }

    /// Encrypt `text` for `card` using optional `nickname` at UTC seconds `time`.
    /// Return the committed message as JSON or a public input or signing error.
    pub fn send(
        &mut self,
        card: &str,
        text: &str,
        nickname: Option<String>,
        time: u32,
    ) -> Result<String, String> {
        Ok(message(self.0.send(card, text, nickname.as_deref(), time)?).to_string())
    }

    /// Return JSON for the readable message at `journal` and `number` or null. Reject bad addresses.
    pub fn read(&self, journal: &str, number: &str) -> Result<String, String> {
        Ok(self
            .0
            .read(journal, number)?
            .map_or(Value::Null, message)
            .to_string())
    }

    /// Return up to `limit` messages with `account` before the optional `before` cursor.
    /// Produce a newest-first JSON array or reject malformed requests.
    pub fn list(
        &self,
        account: &str,
        before: Option<String>,
        limit: u32,
    ) -> Result<String, String> {
        let rows = self.0.list(account, before.as_deref(), limit)?;
        Ok(Value::Array(rows.into_iter().map(message).collect()).to_string())
    }

    /// Return visible contacts and conversations as a JSON array, or a pending backup error.
    pub fn conversations(&self) -> Result<String, String> {
        Ok(Value::Array(self.0.conversations()?.into_iter().map(peer).collect()).to_string())
    }

    /// Verify `bytes` and return the number of new records. Reject damaged segments atomically.
    pub fn import_lot(&mut self, bytes: &[u8]) -> Result<usize, String> {
        Ok(self.0.import(bytes)?)
    }

    /// Return the signed record at `journal` and `number` as a LOT segment or reject access.
    pub fn export_lot(&self, journal: &str, number: &str) -> Result<Vec<u8>, String> {
        Ok(self.0.export(journal, number)?)
    }
}
