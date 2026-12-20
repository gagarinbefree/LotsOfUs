//! Optional local JSON-RPC adapter. One trusted parent owns one private process.
#![forbid(unsafe_code)]
use lotsofus_api::v1::{self, ApiError, Session, StorageError};
use serde_json::{Value, json};
use std::io::{self, BufRead, IsTerminal, Read, Write};
use zeroize::Zeroizing;

/// Maximum UTF-8 bytes before LF. Enough for a hex-encoded signed block.
const MAX: usize = 135_168;
/// Stable method names exposed by this transport.
const METHODS: &[&str] = &[
    "core.getVersion",
    "core.getCapabilities",
    "account.previewNickname",
    "account.register",
    "account.getProfile",
    "account.getRecoveryPhrase",
    "account.confirmRecoveryPhrase",
    "account.restore",
    "account.logout",
    "account.rememberDevice",
    "account.resumeDevice",
    "account.forgetDevice",
    "messages.verifiedNickname",
];

/// A protocol error number and a constant public classification.
type Failure = (i32, &'static str);
/// Invalid or missing named parameters.
const PARAMS: Failure = (-32602, "INVALID_PARAMS");
/// Missing session for an account operation.
const EMPTY: Failure = (-32001, "NO_SESSION");

/// Translate public API failure `error` into a stable transport code without input data.
fn failure(error: ApiError) -> Failure {
    match error {
        ApiError::InvalidNickname => (-32003, "INVALID_NICKNAME"),
        ApiError::InvalidRecoveryPhrase => (-32004, "INVALID_RECOVERY_PHRASE"),
        ApiError::BackupUnavailable => (-32005, "BACKUP_UNAVAILABLE"),
        ApiError::InvalidBlock => (-32006, "INVALID_BLOCK"),
        ApiError::Unavailable => (-32007, "UNAVAILABLE"),
    }
}

/// Translate storage failure `error` into a stable numeric code and public message.
fn storage_failure(error: StorageError) -> Failure {
    match error {
        StorageError::InvalidSlot => (-32008, "INVALID_SLOT"),
        StorageError::BackupPending => (-32009, "BACKUP_PENDING"),
        StorageError::DeviceConflict => (-32010, "DEVICE_CONFLICT"),
        StorageError::StorageUnavailable => (-32011, "STORAGE_UNAVAILABLE"),
    }
}

/// Return lowercase hex for public identifier `bytes` without exposing a private key.
fn hex(bytes: [u8; 32]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(64), |mut encoded, byte| {
            use std::fmt::Write;
            let _ = write!(encoded, "{byte:02x}");
            encoded
        })
}

/// Return the two public identifiers of `session`.
fn profile(session: &Session) -> Value {
    json!({"accountId":hex(session.account_id()),"journalId":hex(session.journal_id())})
}

/// Consume the sole string `key` in `params` or reject malformed and additional fields.
fn argument(mut params: Value, key: &str) -> Result<String, Failure> {
    let fields = params.as_object_mut().ok_or(PARAMS)?;
    if fields.len() != 1 {
        return Err(PARAMS);
    }
    match fields.remove(key) {
        Some(Value::String(value)) => Ok(value),
        _ => Err(PARAMS),
    }
}

/// Decode a hexadecimal signed `block` and return a public name or a framing or validation error.
fn inspect(block: &str) -> Result<Value, Failure> {
    if !block.len().is_multiple_of(2) || !block.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PARAMS);
    }
    let mut record = Vec::with_capacity(block.len() / 2);
    for i in (0..block.len()).step_by(2) {
        record.push(u8::from_str_radix(&block[i..i + 2], 16).map_err(|_| PARAMS)?);
    }
    let nickname = v1::verified_nickname(&record).map_err(failure)?;
    Ok(json!({"nickname":nickname}))
}

/// Dispatch `method` with named `params` against the process-local `session`.
/// Return a JSON value or a constant error. Reject replacement of a live device.
fn dispatch(session: &mut Option<Session>, method: &str, params: Value) -> Result<Value, Failure> {
    if !METHODS.contains(&method) {
        return Err((-32601, "METHOD_NOT_FOUND"));
    }
    match method {
        "account.previewNickname" => {
            let draft = v1::preview(&argument(params, "nickname")?);
            Ok(json!({"name":draft.name,"tooLong":draft.too_long}))
        }
        "messages.verifiedNickname" => inspect(&argument(params, "block")?),
        "account.rememberDevice" | "account.forgetDevice" => {
            let slot = argument(params, "slot")?;
            let device = session.as_ref().ok_or(EMPTY)?;
            if method == "account.rememberDevice" {
                device.remember(&slot)
            } else {
                device.forget(&slot)
            }
            .map_err(storage_failure)?;
            Ok(Value::Bool(true))
        }
        "account.resumeDevice" => {
            if session.is_some() {
                return Err((-32002, "SESSION_ACTIVE"));
            }
            let slot = argument(params, "slot")?;
            let saved = Session::resume(&slot).map_err(storage_failure)?;
            Ok(saved.map_or(Value::Null, |device| profile(session.insert(device))))
        }
        "account.register" | "account.restore" => {
            if session.is_some() {
                return Err((-32002, "SESSION_ACTIVE"));
            }
            let device = if method == "account.register" {
                Session::register(&argument(params, "nickname")?)
            } else {
                Session::restore(argument(params, "words")?)
            }
            .map_err(failure)?;
            Ok(profile(session.insert(device)))
        }
        _ if !params.as_object().is_some_and(|p| p.is_empty()) => Err(PARAMS),
        "core.getVersion" => Ok(json!({"apiVersion":v1::VERSION})),
        "core.getCapabilities" => Ok(json!({"methods":METHODS,"deviceStorage":v1::DEVICE_STORAGE})),
        "account.getProfile" => Ok(profile(session.as_ref().ok_or(EMPTY)?)),
        "account.getRecoveryPhrase" => {
            let words = session.as_ref().ok_or(EMPTY)?.reveal().map_err(failure)?;
            Ok(json!({"words":words}))
        }
        "account.confirmRecoveryPhrase" => {
            let id = session.as_mut().ok_or(EMPTY)?.confirm().map_err(failure)?;
            Ok(json!({"accountId":hex(id)}))
        }
        "account.logout" => {
            session.take().ok_or(EMPTY)?;
            Ok(Value::Bool(true))
        }
        _ => Err((-32601, "METHOD_NOT_FOUND")),
    }
}

/// Return a fixed JSON-RPC rejection for `id`, numeric `code` and public `message`.
fn reject(id: Value, (code, message): Failure) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

/// Decode bounded `line` for `session` and return one response for this request-only profile.
/// Reject missing or non-numeric IDs before any side effects.
fn reply(session: &mut Option<Session>, line: &[u8]) -> Value {
    let bad = || reject(Value::Null, (-32600, "INVALID_REQUEST"));
    if line.len() > MAX {
        return bad();
    }
    let Ok(mut request) = serde_json::from_slice::<Value>(line) else {
        return reject(Value::Null, (-32700, "PARSE_ERROR"));
    };
    let Some(fields) = request.as_object_mut() else {
        return bad();
    };
    let Some(id) = fields.remove("id").filter(Value::is_u64) else {
        return bad();
    };
    let Some(Value::String(method)) = fields.remove("method") else {
        return bad();
    };
    let params = fields.remove("params").unwrap_or_else(|| json!({}));
    if fields.remove("jsonrpc").as_ref().and_then(Value::as_str) != Some("2.0")
        || !fields.is_empty()
    {
        return bad();
    }
    match dispatch(session, &method, params) {
        Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
        Err(error) => reject(id, error),
    }
}

/// Process LF-terminated requests from `input` in order, flush responses to `output` and
/// release the session at EOF. Return I/O errors without logging payloads.
fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut session = None;
    loop {
        let mut line = Zeroizing::new(Vec::new());
        input
            .by_ref()
            .take((MAX + 1) as u64)
            .read_until(b'\n', &mut line)?;
        if line.last() == Some(&b'\n') {
            line.pop();
        } else if line.len() > MAX {
            input.skip_until(b'\n')?;
        } else {
            return Ok(());
        }
        let response = reply(&mut session, &line);
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
}

/// Accept private pipes only. Return a failure exit status for a terminal or broken I/O.
fn main() -> std::process::ExitCode {
    if io::stdin().is_terminal()
        || io::stdout().is_terminal()
        || serve(io::stdin().lock(), io::stdout().lock()).is_err()
    {
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}
