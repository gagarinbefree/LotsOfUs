//! Optional local JSON-RPC adapter. One trusted parent owns one private process.
#![forbid(unsafe_code)]
/// JSON values shared with the WebAssembly adapter.
mod client_json;
use client_json::{message, peer};
use lotsofus_api::v1::{
    self, ApiError, ArchiveFailure, ArchiveStatus, ImportResult, Session, StorageError, hex,
};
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
    "network.start",
    "network.bootstrap",
    "network.relay",
    "network.traverse",
    "network.discover",
    "network.dial",
    "network.connect",
    "network.connectRoutes",
    "network.status",
    "network.refresh",
    "contacts.createInvitation",
    "contacts.previewInvitation",
    "network.startupPeers",
    "network.setStartupPeers",
    "network.savedPeers",
    "network.setSavedPeers",
    "network.statistics",
    "network.peers",
    "sync.status",
    "network.stop",
    "history.get",
    "history.set",
    "history.maintain",
    "archive.open",
    "archive.status",
    "archive.importBlock",
    "archive.readBlock",
    "archive.close",
    "messages.verifiedNickname",
    "account.getContactCard",
    "contacts.verifyCard",
    "contacts.createPrivateInvitation",
    "contacts.previewPrivateInvitation",
    "contacts.acceptPrivateInvitation",
    "messages.send",
    "messages.markRead",
    "messages.receipts",
    "messages.acknowledge",
    "messages.search",
    "drafts.get",
    "drafts.set",
    "messages.read",
    "messages.list",
    "conversations.list",
    "inbox.read",
    "groups.list",
    "groups.activity",
    "groups.messages",
    "groups.send",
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

/// Decode even-length hexadecimal `block` into bytes or reject malformed input.
fn unhex(block: &str) -> Result<Vec<u8>, Failure> {
    if !block.len().is_multiple_of(2) || !block.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PARAMS);
    }
    let mut record = Vec::with_capacity(block.len() / 2);
    for i in (0..block.len()).step_by(2) {
        record.push(u8::from_str_radix(&block[i..i + 2], 16).map_err(|_| PARAMS)?);
    }
    Ok(record)
}

/// Decode and verify signed `block` and return its public name or a framing or validation error.
fn inspect(block: &str) -> Result<Value, Failure> {
    let record = unhex(block)?;
    let nickname = v1::verified_nickname(&record).map_err(failure)?;
    Ok(json!({"nickname":nickname}))
}

/// Return the transport classification for archive `error` without any filesystem diagnostics.
fn archive_failure(error: ArchiveFailure) -> Failure {
    match error {
        ArchiveFailure::BackupPending => storage_failure(StorageError::BackupPending),
        ArchiveFailure::InvalidBlock => failure(ApiError::InvalidBlock),
        ArchiveFailure::InvalidRoot => PARAMS,
        ArchiveFailure::NotOpen => (-32012, "ARCHIVE_CLOSED"),
        ArchiveFailure::AlreadyOpen => (-32013, "ARCHIVE_OPEN"),
        ArchiveFailure::Busy => (-32014, "ARCHIVE_BUSY"),
        ArchiveFailure::Unavailable => (-32015, "ARCHIVE_UNAVAILABLE"),
        ArchiveFailure::Conflict => (-32016, "BLOCK_CONFLICT"),
        ArchiveFailure::Expired => (-32017, "BLOCK_EXPIRED"),
    }
}

/// Encode `status` with decimal strings for lossless unsigned 64-bit values.
fn summary(status: ArchiveStatus) -> Value {
    json!({
        "indexed":status.indexed.to_string(), "rejected":status.rejected.to_string(),
        "incomplete":status.incomplete.to_string(),"duplicates":status.duplicates.to_string(),
        "conflicts":status.conflicts.to_string(),"chain":status.chain,
        "tip":status.tip.map(|tip| json!({"number":tip.number.to_string(),
            "timestamp":tip.timestamp,"hash":hex(tip.hash)}))
    })
}

/// Read one signed record from `device` using exact address fields in `params`.
/// Return hex or null for a missing record. Reject noncanonical decimal numbers.
fn read_record(device: &Session, mut params: Value) -> Result<Value, Failure> {
    let fields = params.as_object_mut().ok_or(PARAMS)?;
    let journal = fields.remove("journalId").ok_or(PARAMS)?;
    let journal = unhex(journal.as_str().ok_or(PARAMS)?)?
        .try_into()
        .map_err(|_| PARAMS)?;
    let text = argument(params, "number")?;
    let number = text.parse::<u64>().map_err(|_| PARAMS)?;
    if number == 0 || text != number.to_string() {
        return Err(PARAMS);
    }
    Ok(device
        .read_block(journal, number)
        .map_err(archive_failure)?
        .map_or(Value::Null, |block| json!({"block":hex(block)})))
}

/// Convert local operation `error` into a path-free public failure.
fn message_failure(error: v1::MessageError) -> Failure {
    use v1::MessageError::*;
    let code = match error {
        Params => -32602,
        Closed => -32012,
        Nickname => -32003,
        Unavailable => -32015,
        Card => -32018,
        Text => -32019,
        Unsafe => -32020,
        Clock => -32021,
    };
    (code, error.code())
}

/// Take optional string `key` from `params`, returning an error for a wrong type.
fn optional(params: &mut Value, key: &str) -> Result<Option<String>, Failure> {
    match params.as_object_mut().ok_or(PARAMS)?.remove(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        _ => Err(PARAMS),
    }
}

/// Take the complete sorted roster and name from `params` and return a typed
/// identity or a public argument error. Session methods validate the roster.
fn group_identity(params: &mut Value) -> Result<v1::Group, Failure> {
    let name = optional(params, "name")?.ok_or(PARAMS)?;
    let members = serde_json::from_value(
        params
            .as_object_mut()
            .ok_or(PARAMS)?
            .remove("members")
            .ok_or(PARAMS)?,
    )
    .map_err(|_| PARAMS)?;
    Ok(v1::Group { name, members })
}

/// Validate named `params` for messaging `method` before mutating `session`.
/// Return the requested result or a fixed failure without logging plaintext.
fn messaging(
    session: &mut Option<Session>,
    method: &str,
    mut params: Value,
) -> Result<Value, Failure> {
    if method == "contacts.verifyCard" {
        let save = optional(&mut params, "save")?;
        let card = argument(params, "card")?;
        let id = match save.as_deref() {
            Some("true") => session.as_mut().ok_or(EMPTY)?.add_contact(&card),
            None | Some("false") => v1::verify_card(&card),
            _ => return Err(PARAMS),
        }
        .map_err(message_failure)?;
        return Ok(json!({"accountId":id}));
    }
    let device = session.as_mut().ok_or(EMPTY)?;
    match method {
        "drafts.get" => device
            .draft(&argument(params, "accountId")?)
            .map(|text| json!({"text":text}))
            .map_err(message_failure),
        "drafts.set" => {
            let text = Zeroizing::new(optional(&mut params, "text")?.ok_or(PARAMS)?);
            device
                .set_draft(&argument(params, "accountId")?, &text)
                .map(|()| Value::Bool(true))
                .map_err(message_failure)
        }

        "messages.acknowledge"=>{
            let nickname=optional(&mut params,"nickname")?;
            device.acknowledge(&argument(params,"cursor")?,nickname.as_deref()).map(Value::Bool).map_err(message_failure)
        }
        "messages.markRead" | "messages.receipts" => {
            let cursors: Vec<String> = serde_json::from_value(
                params
                    .as_object_mut()
                    .ok_or(PARAMS)?
                    .remove("cursors")
                    .ok_or(PARAMS)?,
            )
            .map_err(|_| PARAMS)?;
            let account=argument(params,"accountId")?;
            if method=="messages.receipts"{
              return device.receipts(&account,&cursors).map(|items|json!(items)).map_err(message_failure);
            }
            device
                .mark_read(&account, &cursors)
                .map(|()| Value::Bool(true))
                .map_err(message_failure)
        }

        "groups.send" => {
            let group = group_identity(&mut params)?;
            let nickname = optional(&mut params, "nickname")?;
            let text = Zeroizing::new(argument(params, "text")?);
            Ok(json!(
                device
                    .send_group(&group, &text, nickname.as_deref())
                    .map_err(message_failure)?
            ))
        }
        "groups.messages" => {
            let group = group_identity(&mut params)?;
            let before = optional(&mut params, "before")?;
            let size = optional(&mut params, "limit")?.unwrap_or_else(|| "20".into());
            let limit = size.parse::<u32>().map_err(|_| PARAMS)?;
            if limit.to_string() != size || !params.as_object().is_some_and(|p| p.is_empty()) {
                return Err(PARAMS);
            }
            let rows = device
                .group_messages(&group, before.as_deref(), limit)
                .map_err(message_failure)?;
            Ok(Value::Array(rows.into_iter().map(message).collect()))
        }

        "messages.send" => {
            let nickname = optional(&mut params, "nickname")?;
            let text = Zeroizing::new(optional(&mut params, "text")?.ok_or(PARAMS)?);
            let card = argument(params, "card")?;
            device
                .send_message(&card, &text, nickname.as_deref())
                .map(message)
                .map_err(message_failure)
        }
        "messages.read" => {
            let journal = optional(&mut params, "journalId")?.ok_or(PARAMS)?;
            let n = argument(params, "number")?;
            Ok(device
                .read_message(&journal, &n)
                .map_err(message_failure)?
                .map_or(Value::Null, message))
        }
        "messages.list" | "messages.search" => {
            let query = if method == "messages.search" {
                Some(Zeroizing::new(
                    optional(&mut params, "query")?.ok_or(PARAMS)?,
                ))
            } else {
                None
            };
            let before = optional(&mut params, "before")?;
            let size = optional(&mut params, "limit")?.unwrap_or_else(|| "20".into());
            let limit = size.parse::<u32>().map_err(|_| PARAMS)?;
            if limit.to_string() != size {
                return Err(PARAMS);
            }
            let id = argument(params, "accountId")?;
            let rows = match query {
                Some(q) => device.search_messages(&id, &q, before.as_deref(), limit),
                None => device.list_messages(&id, before.as_deref(), limit),
            }
            .map_err(message_failure)?;
            Ok(Value::Array(rows.into_iter().map(message).collect()))
        }
        "contacts.createPrivateInvitation" => device
            .create_private_invitation(&argument(params,"card")?)
            .map(|code|json!({"text":code.text,"accountId":code.account_id}))
            .map_err(message_failure),
        "contacts.previewPrivateInvitation" => device
            .preview_private_invitation(&argument(params,"text")?)
            .map(|id|json!({"accountId":id}))
            .map_err(message_failure),
        "contacts.acceptPrivateInvitation" => {
            let expected=optional(&mut params,"expectedId")?.ok_or(PARAMS)?;
            device.accept_private_invitation(&argument(params,"text")?,&expected)
                .map(|id|json!({"accountId":id}))
                .map_err(message_failure)
        }
        _ if !params.as_object().is_some_and(|p| p.is_empty()) => Err(PARAMS),
        "inbox.read" => {
            let inbox = device.inbox().map_err(message_failure)?;
            Ok(json!({
                "chats":inbox.chats.into_iter().map(peer).collect::<Vec<_>>(),
                "requests":inbox.requests.into_iter().map(peer).collect::<Vec<_>>(),
                "rules":inbox.rules.into_iter().map(|r|json!({"kind":r.kind,"target":r.target})).collect::<Vec<_>>(),
                "actions":inbox.actions
            }))
        }
        "groups.activity"=>Ok(Value::Array(device.group_activity().map_err(message_failure)?.into_iter().map(|row|
          json!({"name":row.group.name,"members":row.group.members,"localId":row.local_id,"unread":row.unread})).collect())),

        "groups.list" => Ok(Value::Array(
            device
                .groups()
                .map_err(message_failure)?
                .into_iter()
                .map(|g| json!({"name":g.name,"members":g.members}))
                .collect(),
        )),

        "account.getContactCard" => Ok(json!({"card":device.contact_card()})),
        _ => Ok(Value::Array(
            device
                .conversations()
                .map_err(message_failure)?
                .into_iter()
                .map(peer)
                .collect(),
        )),
    }
}

/// Dispatch `method` with named `params` against the process-local `session`.
/// Return a JSON value or a constant error. Reject replacement of a live device.
fn dispatch(session: &mut Option<Session>, method: &str, params: Value) -> Result<Value, Failure> {
    if !METHODS.contains(&method) {
        return Err((-32601, "METHOD_NOT_FOUND"));
    }
    match method {
        "account.getContactCard"
        | "contacts.verifyCard"
        | "contacts.createPrivateInvitation"
        | "contacts.previewPrivateInvitation"
        | "contacts.acceptPrivateInvitation"
        | "messages.send"
        | "messages.receipts"
        | "messages.acknowledge"
        | "messages.markRead"
        | "messages.search"
        | "drafts.get"
        | "drafts.set"
        | "messages.read"
        | "messages.list"
        | "groups.list"
        | "groups.activity"
        | "groups.messages"
        | "groups.send"
        | "inbox.read"
        | "conversations.list" => messaging(session, method, params),
        "account.previewNickname" => {
            let draft = v1::preview(&argument(params, "nickname")?);
            Ok(json!({"name":draft.name,"tooLong":draft.too_long}))
        }
        "messages.verifiedNickname" => inspect(&argument(params, "block")?),
        "network.relay"
        | "network.traverse"
        | "network.discover"
        | "network.bootstrap"
        | "network.start"
        | "network.connect"
        | "network.connectRoutes"
        | "network.dial"
        | "network.status"
        | "network.refresh"
        | "network.stop"
        | "network.statistics"
        | "network.peers"
        | "sync.status"
        | "contacts.createInvitation"
        | "contacts.previewInvitation"
        | "network.startupPeers"
        | "network.setStartupPeers"
        | "network.savedPeers"
        | "network.setSavedPeers" => networking(session.as_mut().ok_or(EMPTY)?, method, params),
        "history.get" | "history.set" | "history.maintain" => {
            history(session.as_mut().ok_or(EMPTY)?, method, params)
        }
        "archive.open" => {
            let root = argument(params, "root")?;
            session
                .as_mut()
                .ok_or(EMPTY)?
                .open_archive(std::path::Path::new(&root))
                .map(summary)
                .map_err(archive_failure)
        }
        "archive.importBlock" => {
            let bytes = unhex(&argument(params, "block")?)?;
            let result = session
                .as_mut()
                .ok_or(EMPTY)?
                .import_block(&bytes)
                .map_err(archive_failure)?;
            Ok(json!(match result {
                ImportResult::Stored => "stored",
                ImportResult::Duplicate => "duplicate",
            }))
        }
        "archive.readBlock" => read_record(session.as_ref().ok_or(EMPTY)?, params),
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
        "archive.status" => session
            .as_ref()
            .ok_or(EMPTY)?
            .archive_status()
            .map(summary)
            .map_err(archive_failure),
        "archive.close" => {
            session
                .as_mut()
                .ok_or(EMPTY)?
                .close_archive()
                .map_err(archive_failure)?;
            Ok(Value::Bool(true))
        }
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

/// Apply `method` with strict named `params` to `session`. Return a public snapshot,
/// acknowledgement or fixed error without transport diagnostics.
fn networking(session: &mut Session, method: &str, mut params: Value) -> Result<Value, Failure> {
    let outcome = match method {
        "network.startupPeers" if params==json!({}) => session.startup_peers().map(|list|json!(list)),
        "network.savedPeers" if params==json!({}) => session.saved_peers().map(|list|json!(list)),
        "contacts.previewInvitation" => session.preview_invitation(&argument(params,"text")?).map(|view|json!({
            "accountId":view.account_id,"card":view.card,"peers":view.peers
        })),
        "network.connectRoutes" | "contacts.createInvitation" | "network.setStartupPeers" | "network.setSavedPeers" => {
            let fields=params.as_object_mut().ok_or(PARAMS)?;
            let peers:Vec<String>=serde_json::from_value(fields.remove("peers").ok_or(PARAMS)?).map_err(|_|PARAMS)?;
            if !fields.is_empty(){return Err(PARAMS);}
            if method == "network.connectRoutes" {
                session.connect_routes(&peers).map(|()| Value::Bool(true))
            } else if method == "contacts.createInvitation" {
                session.create_invitation(&peers).map(|text|json!({"text":text}))
            } else if method == "network.setStartupPeers" {
                session.set_startup_peers(&peers).map(|list|json!(list))
            } else {
                session.set_saved_peers(&peers).map(|list|json!(list))
            }
        }
        "network.statistics" if params == json!({}) => session.network_statistics().map(|s| json!({
            "connected":s.connected, "waiting":s.waiting, "sentBytes":s.sent_bytes.to_string(),
            "receivedBytes":s.received_bytes.to_string(), "sentBlocks":s.sent_blocks.to_string(),
            "receivedBlocks":s.received_blocks.to_string(), "retries":s.retries.to_string(), "lastError":s.last_error
        })),
        "network.peers" if params == json!({}) => session.network_peers().map(|rows|
            Value::Array(rows.into_iter().map(|p|json!({"id":p.id,"connected":p.connected,"pinned":p.pinned,"routes":p.routes})).collect())),
        "sync.status" if params == json!({}) => session.sync_status().map(|s| json!({
            "running":s.running,"active":s.active,"lastSuccess":s.last_success.map(|v|v.to_string())
        })),
        "network.connect" => session
            .connect(&argument(params, "address")?)
            .map(|()| Value::Bool(true)),
        "network.dial" => session
            .dial(&argument(params, "address")?)
            .map(|()| Value::Bool(true)),
        "network.refresh" if params == json!({}) => session.refresh_network().map(|()| Value::Bool(true)),

        "network.stop" if params == json!({}) => session.stop_network().map(|()| Value::Bool(true)),
        "network.relay" => {
            let listen = optional(&mut params, "listen")?;
            session
                .relay(listen.as_deref(), &argument(params, "address")?)
                .map(|s| json!({"running":s.running,"addresses":s.addresses,"peers":s.peers}))
        }
        "network.bootstrap" | "network.traverse" | "network.discover" => {
            let listen = optional(&mut params, "listen")?;
            let fields = params.as_object_mut().ok_or(PARAMS)?;
            let discover = if method!="network.bootstrap"{false}else{fields
                .remove("discover")
                .and_then(|v| v.as_bool())
                .ok_or(PARAMS)?};
            let peers: Vec<String> = serde_json::from_value(fields.remove("peers").ok_or(PARAMS)?)
                .map_err(|_| PARAMS)?;
            if !fields.is_empty() {
                return Err(PARAMS);
            }
            match method{
                "network.traverse"=>session.traverse(listen.as_deref(), &peers),
                "network.discover"=>session.discover(listen.as_deref(), &peers),
                _=>session.bootstrap(listen.as_deref(), discover, &peers),
            }
                .map(|s| json!({"running":s.running,"addresses":s.addresses,"peers":s.peers}))
        }
        "network.start" | "network.status" => {
            let listen = if method == "network.start" {
                optional(&mut params, "listen")?
            } else {
                None
            };
            if params != json!({}) {
                return Err(PARAMS);
            }
            let result = if method == "network.start" {
                session.start_network(listen.as_deref())
            } else {
                session.network_status()
            };
            result.map(|s| json!({"running":s.running,"addresses":s.addresses,"peers":s.peers}))
        }
        _ => return Err(PARAMS),
    };
    use v1::NetworkError::*;
    outcome.map_err(|error| match error {
        Closed => (-32012, "ARCHIVE_CLOSED"),
        Running => (-32022, "NETWORK_RUNNING"),
        Stopped => (-32023, "NETWORK_STOPPED"),
        Address => (-32024, "INVALID_ADDRESS"),
        Unavailable => (-32025, "NETWORK_UNAVAILABLE"),
    })
}

/// Execute history `method` with strict `params` for `session`. Return the local choice
/// and optional cleanup counts or a fixed validation or storage error.
fn history(session: &mut Session, method: &str, params: Value) -> Result<Value, Failure> {
    let classify = |err| match err {
        v1::HistoryError::Closed => (-32012, "ARCHIVE_CLOSED"),
        v1::HistoryError::InvalidDays => PARAMS,
        v1::HistoryError::Unavailable => (-32015, "ARCHIVE_UNAVAILABLE"),
    };
    let report = match method {
        "history.set" => session.set_history(&argument(params, "days")?),
        "history.maintain" if params == json!({}) => session.maintain_history(),
        "history.get" if params == json!({}) => {
            return Ok(json!({"days":session.history().map_err(classify)?}));
        }
        _ => return Err(PARAMS),
    }
    .map_err(classify)?;
    Ok(
        json!({"days":report.days,"removed":report.removed.to_string(),"preserved":report.preserved.to_string()}),
    )
}
