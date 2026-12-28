//! Local account enrollment and recovery, nickname checks and authenticated record inspection.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

use crate::frb_generated::StreamSink;
use lotsofus_api::v1;

/// Return the version of the shared client contract for compatibility checks.
#[flutter_rust_bridge::frb(sync)]
pub fn api_version() -> String {
    v1::VERSION.to_owned()
}

/// A draft that is safe to preview, or the reason why the preview stays disabled.
pub struct NicknamePreview {
    /// The original Unicode spelling without surrounding whitespace, empty on rejection.
    pub name: String,
    /// Whether a nonblank draft exceeded the protocol's encoded length.
    pub too_long: bool,
}

/// Check the untrusted editor text in `input` using the account registration rule.
///
/// Returns the accepted spelling or an empty name and a flag distinguishing
/// an oversized draft from an empty one. This operation never creates keys.
#[flutter_rust_bridge::frb(sync)]
pub fn preview_nickname(input: String) -> NicknamePreview {
    let draft = v1::preview(&input);
    NicknamePreview {
        name: draft.name,
        too_long: draft.too_long,
    }
}

/// Authenticate signed binary `records` in order and send each public nickname to `sink`.
///
/// Close the stream on completion or cancellation. Send a fixed error event on
/// malformed input so no unverified name or record details reach the caller.
pub fn verified_nicknames(records: Vec<Vec<u8>>, sink: StreamSink<String>) {
    for record in records {
        let Ok(name) = v1::verified_nickname(&record) else {
            let _ = sink.add_error("Invalid signed block".to_owned());
            return;
        };
        if sink.add(name.to_owned()).is_err() {
            break;
        }
    }
}

/// Own a single device and its pending backup entirely in native memory.
/// Dart receives a handle and can request the recovery text only until confirmation.
#[flutter_rust_bridge::frb(opaque)]
pub struct Enrollment {
    session: v1::Session,
}

/// Register the untrusted nickname `name` on a worker and return a new local session.
/// Return no handle on validation, randomness or key creation failure.
pub fn enroll(name: String) -> Option<Enrollment> {
    v1::Session::register(&name)
        .ok()
        .map(|session| Enrollment { session })
}

/// Restore a fresh device from the untrusted English recovery `words` on a worker.
/// Return no session on malformed input or device creation failure. No fallback
/// registration takes place. Do not retain a backup that the user already has.
pub fn restore_account(words: String) -> Option<Enrollment> {
    v1::Session::restore(words)
        .ok()
        .map(|session| Enrollment { session })
}

/// Return the protected session in `slot`, None when empty or a fixed error on access failure.
pub fn resume_device(slot: String) -> Result<Option<Enrollment>, String> {
    v1::Session::resume(&slot)
        .map(|saved| saved.map(|session| Enrollment { session }))
        .map_err(|_| "STORAGE_UNAVAILABLE".to_owned())
}

/// Path-free summary of the verified archive and this device's trusted journal.
pub struct ArchiveView {
    /// Number of verified records represented as unsigned decimal text.
    pub indexed: String,
    /// Rejected records in the last replay.
    pub rejected: String,
    /// Segments with torn tails.
    pub incomplete: String,
    /// Repeated copies seen during replay.
    pub duplicates: String,
    /// Signed conflicts on disk.
    pub conflicts: String,
    /// Stable public chain state.
    pub chain: String,
    /// Trusted sequence, absent for a new journal.
    pub tip_number: Option<String>,
    /// UTC Unix seconds at the trusted tip.
    pub tip_timestamp: Option<u32>,
    /// Digest of the trusted signed record.
    pub tip_hash: Option<Vec<u8>>,
}

/// Return the transport representation of public API snapshot `status`.
fn archive_view(status: v1::ArchiveStatus) -> ArchiveView {
    ArchiveView {
        indexed: status.indexed.to_string(),
        rejected: status.rejected.to_string(),
        incomplete: status.incomplete.to_string(),
        duplicates: status.duplicates.to_string(),
        conflicts: status.conflicts.to_string(),
        chain: status.chain.to_owned(),
        tip_number: status.tip.map(|tip| tip.number.to_string()),
        tip_timestamp: status.tip.map(|tip| tip.timestamp),
        tip_hash: status.tip.map(|tip| tip.hash.to_vec()),
    }
}

/// Map `error` to a fixed public message without disclosing paths or records.
fn archive_error(error: v1::ArchiveFailure) -> String {
    use v1::ArchiveFailure::*;
    match error {
        BackupPending => "BACKUP_PENDING",
        AlreadyOpen => "ARCHIVE_OPEN",
        NotOpen => "ARCHIVE_CLOSED",
        Busy => "ARCHIVE_BUSY",
        InvalidRoot => "INVALID_PARAMS",
        InvalidBlock => "INVALID_BLOCK",
        Expired => "BLOCK_EXPIRED",
        Conflict => "BLOCK_CONFLICT",
        Unavailable => "ARCHIVE_UNAVAILABLE",
    }
    .to_owned()
}

/// Expose public identifiers and restrict backup access to the review step.
impl Enrollment {
    /// Open the absolute archive `root` and return its verified summary or a fixed failure.
    pub fn open_archive(&mut self, root: String) -> Result<ArchiveView, String> {
        self.session
            .open_archive(std::path::Path::new(&root))
            .map(archive_view)
            .map_err(archive_error)
    }

    /// Return the current archive summary or a fixed error when closed.
    pub fn archive_status(&self) -> Result<ArchiveView, String> {
        self.session
            .archive_status()
            .map(archive_view)
            .map_err(archive_error)
    }

    /// Store authenticated `block` and return stored, duplicate or a fixed failure.
    pub fn import_block(&mut self, block: Vec<u8>) -> Result<String, String> {
        self.session
            .import_block(&block)
            .map(|result| match result {
                v1::ImportResult::Stored => "stored".to_owned(),
                v1::ImportResult::Duplicate => "duplicate".to_owned(),
            })
            .map_err(archive_error)
    }

    /// Read signed bytes from `journal` at decimal `number`, returning None for absent
    /// records or a fixed error for invalid parameters and storage failures.
    pub fn read_block(&self, journal: Vec<u8>, number: String) -> Result<Option<Vec<u8>>, String> {
        let key = journal
            .try_into()
            .map_err(|_| "INVALID_PARAMS".to_owned())?;
        let n = number
            .parse::<u64>()
            .map_err(|_| "INVALID_PARAMS".to_owned())?;
        if n == 0 || n.to_string() != number {
            return Err("INVALID_PARAMS".to_owned());
        }
        self.session.read_block(key, n).map_err(archive_error)
    }

    /// Drop the session's active archive or report an already closed attachment.
    pub fn close_archive(&mut self) -> Result<(), String> {
        self.session.close_archive().map_err(archive_error)
    }

    /// Persist this confirmed device in `slot`. Return false if the OS or API refuses.
    pub fn remember_device(&self, slot: String) -> bool {
        self.session.remember(&slot).is_ok()
    }

    /// Remove only this device from `slot` and return whether the operation succeeded.
    pub fn forget_device(&self, slot: String) -> bool {
        self.session.forget(&slot).is_ok()
    }

    /// Return the public identifier shared by all devices for this account.
    #[flutter_rust_bridge::frb(sync)]
    pub fn account_id(&self) -> Vec<u8> {
        self.session.account_id().to_vec()
    }

    /// Return the public signing key of this device's independent journal.
    #[flutter_rust_bridge::frb(sync)]
    pub fn journal_id(&self) -> Vec<u8> {
        self.session.journal_id().to_vec()
    }

    /// Return the words for explicit display, or nothing after confirmation.
    /// The caller must discard its display copy when the screen loses focus.
    #[flutter_rust_bridge::frb(sync)]
    pub fn reveal(&self) -> Option<String> {
        self.session.reveal().ok().map(str::to_owned)
    }

    /// Drop the native backup, keep the device and return its public account ID.
    /// Repeating the operation returns nothing.
    #[flutter_rust_bridge::frb(sync)]
    pub fn confirm(&mut self) -> Option<Vec<u8>> {
        self.session.confirm().ok().map(|id| id.to_vec())
    }
}

/// Plaintext intended for the active account. Never log these values.
pub struct ChatItem {
    /// Public journal identifier.
    pub journal_id: String,
    /// Decimal sequence number.
    pub number: String,
    /// Other participant.
    pub account_id: String,
    /// Authenticated sender's name.
    pub nickname: String,
    /// UTC Unix seconds.
    pub timestamp: u32,
    /// True for messages sent by the active account.
    pub outgoing: bool,
    /// Body after participant authentication.
    pub text: String,
    /// Use as the exclusive boundary for an older page.
    pub cursor: String,
}

/// A local peer with optional public routing information.
pub struct ChatPeer {
    /// Verified peer identity.
    pub account_id: String,
    /// Saved public contact card.
    pub card: Option<String>,
    /// Latest known incoming display name.
    pub nickname: Option<String>,
    /// Latest activity in UTC Unix seconds.
    pub timestamp: Option<u32>,
    /// Local count or none when reading progress cannot be authenticated.
    pub unread: Option<u32>,
}

/// Convert `item` to a Dart-facing record without serializing user content to JSON.
fn chat_item(item: v1::Message) -> ChatItem {
    ChatItem {
        journal_id: item.journal_id,
        number: item.number,
        account_id: item.account_id,
        nickname: item.nickname,
        timestamp: item.timestamp,
        outgoing: item.outgoing,
        text: item.text,
        cursor: item.cursor,
    }
}

/// Return the stable, data-free name associated with `error`.
fn chat_error(error: v1::MessageError) -> String {
    error.code().to_owned()
}

/// Verified public contact plus untrusted endpoints for an explicit preview.
pub struct InvitationView {
    /// Canonical card for later contact consent.
    pub card: String,
    /// Account identifier authenticated by this contact.
    pub account_id: String,
    /// Suggested endpoints kept separate from trusted addresses.
    pub peers: Vec<String>,
}

/// Issued invitation text and verified recipient for local review.
pub struct PrivateInvitationView {
    /// Fresh QR and clipboard payload.
    pub text: String,
    /// Authenticated recipient account.
    pub account_id: String,
}

/// Expose participant operations on the same opaque client session.
impl Enrollment {
    /// Return this contact's invitation for optional `peers` or a fixed validation error.
    pub fn create_invitation(&self, peers: Vec<String>) -> Result<String, String> {
        self.session
            .create_invitation(&peers)
            .map_err(network_error)
    }

    /// Check `text` offline and return a public preview or a fixed validation error.
    pub fn preview_invitation(&self, text: String) -> Result<InvitationView, String> {
        self.session
            .preview_invitation(&text)
            .map(|p| InvitationView {
                card: p.card,
                account_id: p.account_id,
                peers: p.peers,
            })
            .map_err(network_error)
    }

    /// Return a private code for `card` and the verified recipient ID or a fixed error.
    pub fn create_private_invitation(&self, card: String) -> Result<PrivateInvitationView, String> {
        self.session
            .create_private_invitation(&card)
            .map(|p| PrivateInvitationView {
                text: p.text,
                account_id: p.account_id,
            })
            .map_err(chat_error)
    }

    /// Return the issuer ID in `text` without saving or return a fixed error.
    pub fn preview_private_invitation(&self, text: String) -> Result<String, String> {
        self.session
            .preview_private_invitation(&text)
            .map_err(chat_error)
    }

    /// Recheck `text` against `expected_id` and return the saved account ID or a fixed error.
    pub fn accept_private_invitation(
        &mut self,
        text: String,
        expected_id: String,
    ) -> Result<String, String> {
        self.session
            .accept_private_invitation(&text, &expected_id)
            .map_err(chat_error)
    }

    /// Return the public contact card for deliberate sharing.
    pub fn contact_card(&self) -> String {
        self.session.contact_card()
    }

    /// Verify `card` and return its account ID. Persist only when `save` is true.
    pub fn verify_card(&mut self, card: String, save: bool) -> Result<String, String> {
        if save {
            self.session.add_contact(&card)
        } else {
            v1::verify_card(&card)
        }
        .map_err(chat_error)
    }

    /// Commit `text` addressed to `card` with optional `nickname`. Return the local record
    /// after durable storage or a stable failure without any plaintext.
    pub fn send_message(
        &mut self,
        card: String,
        text: String,
        nickname: Option<String>,
    ) -> Result<ChatItem, String> {
        self.session
            .send_message(&card, &text, nickname.as_deref())
            .map(chat_item)
            .map_err(chat_error)
    }

    /// Read `journal` at decimal `number`, returning an authenticated message or absence.
    pub fn read_message(
        &self,
        journal: String,
        number: String,
    ) -> Result<Option<ChatItem>, String> {
        self.session
            .read_message(&journal, &number)
            .map(|row| row.map(chat_item))
            .map_err(chat_error)
    }

    /// Return at most `limit` items for `account` older than `before`, propagating errors.
    pub fn list_messages(
        &self,
        account: String,
        before: Option<String>,
        limit: u32,
    ) -> Result<Vec<ChatItem>, String> {
        self.session
            .list_messages(&account, before.as_deref(), limit)
            .map(|items| items.into_iter().map(chat_item).collect())
            .map_err(chat_error)
    }

    /// Return retained direct acknowledgements among `cursors` for `account` or a public error.
    pub fn receipts(&self, account: String, cursors: Vec<String>) -> Result<Vec<String>, String> {
        self.session
            .receipts(&account, &cursors)
            .map_err(chat_error)
    }

    /// Confirm `cursor` with optional recovery `nickname`, returning false for duplicates or an error on failure.
    pub fn acknowledge(
        &mut self,
        cursor: String,
        nickname: Option<String>,
    ) -> Result<bool, String> {
        self.session
            .acknowledge(&cursor, nickname.as_deref())
            .map_err(chat_error)
    }

    /// Persist opened `cursors` from `account`. Return success or a fixed message error.
    pub fn mark_read(&mut self, account: String, cursors: Vec<String>) -> Result<(), String> {
        self.session
            .mark_read(&account, &cursors)
            .map_err(chat_error)
    }

    /// Return the local draft for `account` or a fixed storage or parameter failure.
    pub fn draft(&self, account: String) -> Result<String, String> {
        self.session.draft(&account).map_err(chat_error)
    }

    /// Save `text` for `account`. Return success after persistence or a fixed error.
    pub fn set_draft(&mut self, account: String, text: String) -> Result<(), String> {
        self.session.set_draft(&account, &text).map_err(chat_error)
    }

    /// Find `query` in the thread with `account` older than `before`.
    /// Return up to `limit` readable matches or a fixed error.
    pub fn search_messages(
        &self,
        account: String,
        query: String,
        before: Option<String>,
        limit: u32,
    ) -> Result<Vec<ChatItem>, String> {
        self.session
            .search_messages(&account, &query, before.as_deref(), limit)
            .map(|items| items.into_iter().map(chat_item).collect())
            .map_err(chat_error)
    }

    /// Return local activity for all readable groups or a public error.
    pub fn group_activity(&self) -> Result<Vec<GroupActivityView>, String> {
        self.session
            .group_activity()
            .map(|rows| {
                rows.into_iter()
                    .map(|r| GroupActivityView {
                        name: r.group.name,
                        members: r.group.members,
                        local_id: r.local_id,
                        unread: r.unread,
                    })
                    .collect()
            })
            .map_err(chat_error)
    }

    /// Return distinct group identities from readable records or a stable archive error.
    pub fn groups(&self) -> Result<Vec<GroupView>, String> {
        self.session
            .groups()
            .map(|rows| {
                rows.into_iter()
                    .map(|g| GroupView {
                        name: g.name,
                        members: g.members,
                    })
                    .collect()
            })
            .map_err(chat_error)
    }

    /// Return up to `limit` readable bodies before `before` for `name` and complete
    /// `members`. Forward the API's fixed error for invalid identities and archives.
    pub fn group_messages(
        &self,
        name: String,
        members: Vec<String>,
        before: Option<String>,
        limit: u32,
    ) -> Result<Vec<ChatItem>, String> {
        self.session
            .group_messages(&v1::Group { name, members }, before.as_deref(), limit)
            .map(|items| items.into_iter().map(chat_item).collect())
            .map_err(chat_error)
    }

    /// Send `text` with optional `nickname` to `name` and the complete roster
    /// `members`. Return committed copy count or propagate the stable failure.
    pub fn send_group(
        &mut self,
        name: String,
        members: Vec<String>,
        text: String,
        nickname: Option<String>,
    ) -> Result<u32, String> {
        self.session
            .send_group(&v1::Group { name, members }, &text, nickname.as_deref())
            .map_err(chat_error)
    }

    /// Return a consistent native inbox snapshot or the public archive failure.
    pub fn inbox(&self) -> Result<InboxView, String> {
        let view = self.session.inbox().map_err(chat_error)?;
        Ok(InboxView {
            chats: view.chats.into_iter().map(inbox_peer).collect(),
            requests: view.requests.into_iter().map(inbox_peer).collect(),
            actions: view.actions,
            rules: view
                .rules
                .into_iter()
                .map(|r| InboxRuleView {
                    kind: r.kind,
                    target: r.target,
                })
                .collect(),
        })
    }

    /// Return local contacts and conversations or a fixed archive error.
    pub fn conversations(&self) -> Result<Vec<ChatPeer>, String> {
        self.session
            .conversations()
            .map(|rows| rows.into_iter().map(inbox_peer).collect())
            .map_err(chat_error)
    }
}

/// Convert a single verified `peer` into its transport summary without changing visibility.
fn inbox_peer(peer: v1::Conversation) -> ChatPeer {
    ChatPeer {
        account_id: peer.account_id,
        card: peer.card,
        nickname: peer.nickname,
        timestamp: peer.timestamp,
        unread: peer.unread,
    }
}

/// A single device preference in the public inbox view.
pub struct InboxRuleView {
    /// Stable purpose from the public API.
    pub kind: String,
    /// Full identifier or supported privacy setting.
    pub target: String,
}

/// A transport snapshot with no plaintext message bodies.
pub struct InboxView {
    /// Contacts and ordinary threads.
    pub chats: Vec<ChatPeer>,
    /// Unreviewed authors.
    pub requests: Vec<ChatPeer>,
    /// Supported preference operations.
    pub actions: Vec<String>,
    /// Device-local decisions.
    pub rules: Vec<InboxRuleView>,
}

/// Private counters and a draft key for one verified roster.
pub struct GroupActivityView {
    /// Exact group name.
    pub name: String,
    /// Complete canonical membership.
    pub members: Vec<String>,
    /// Draft namespace in the current archive.
    pub local_id: String,
    /// Count of incoming unread messages when progress is available.
    pub unread: Option<u32>,
}

/// Public projection of an immutable group identity.
pub struct GroupView {
    /// Exact user-supplied group name.
    pub name: String,
    /// Sorted account identifiers including the caller.
    pub members: Vec<String>,
}

/// Transport identity without addresses or message credentials.
pub struct PeerView {
    /// Public transport identity.
    pub id: String,
    /// Currently authenticated.
    pub connected: bool,
    /// Caller requested reconnection.
    pub pinned: bool,
    /// Live transport labels without addresses.
    pub routes: Vec<String>,
}

/// A single worker sample with decimal counters for portable clients.
pub struct ActivityView {
    /// Listener running.
    pub running: bool,
    /// Connected identities.
    pub connected: u32,
    /// Disconnected retry targets.
    pub waiting: u32,
    /// Active pulls.
    pub active: u32,
    /// Last completed scan in UTC seconds.
    pub last_success: Option<String>,
    /// Last failure category.
    pub last_error: Option<String>,
    /// Newly accepted blocks.
    pub received_blocks: String,
    /// Blocks submitted to the transport.
    pub sent_blocks: String,
    /// Received application payload bytes.
    pub received_bytes: String,
    /// Submitted application payload bytes.
    pub sent_bytes: String,
    /// Scheduled repeat dials.
    pub retries: String,
    /// Current identities only.
    pub peers: Vec<PeerView>,
}

/// Local listener state without disclosing remote peer addresses.
pub struct NetworkView {
    /// True for an active listener.
    pub running: bool,
    /// Endpoints with the current transport identity.
    pub addresses: Vec<String>,
    /// Count of authenticated remote transports.
    pub peers: u32,
}

/// Convert public `state` into the typed native result returned to Dart.
fn network_view(state: v1::NetworkStatus) -> NetworkView {
    NetworkView {
        running: state.running,
        addresses: state.addresses,
        peers: state.peers,
    }
}

/// Return the stable code for `error` without socket or user details.
fn network_error(error: v1::NetworkError) -> String {
    use v1::NetworkError::*;
    match error {
        Closed => "ARCHIVE_CLOSED",
        Running => "NETWORK_RUNNING",
        Stopped => "NETWORK_STOPPED",
        Address => "INVALID_ADDRESS",
        Unavailable => "NETWORK_UNAVAILABLE",
    }
    .to_owned()
}

/// Network operations use only the public session API.
impl Enrollment {
    /// Start listening on optional `listen`. Return bound endpoints or a fixed failure.
    pub fn start_network(&mut self, listen: Option<String>) -> Result<NetworkView, String> {
        self.session
            .start_network(listen.as_deref())
            .map(network_view)
            .map_err(network_error)
    }

    /// Start a directory on `listen` using approved `peers`. Return a local snapshot or a network error.
    pub fn discover(
        &mut self,
        listen: Option<String>,
        peers: Vec<String>,
    ) -> Result<NetworkView, String> {
        self.session
            .discover(listen.as_deref(), &peers)
            .map(network_view)
            .map_err(network_error)
    }

    /// Bind `listen` and enable AutoNAT through `peers` until stop.
    /// Return local endpoints or a fixed failure without secret diagnostics.
    pub fn traverse(
        &mut self,
        listen: Option<String>,
        peers: Vec<String>,
    ) -> Result<NetworkView, String> {
        self.session
            .traverse(listen.as_deref(), &peers)
            .map(network_view)
            .map_err(network_error)
    }

    /// Bind `listen` and request relay service at pinned `address`.
    /// Return the local snapshot or a fixed failure without secret diagnostics.
    pub fn relay(
        &mut self,
        listen: Option<String>,
        address: String,
    ) -> Result<NetworkView, String> {
        self.session
            .relay(listen.as_deref(), &address)
            .map(network_view)
            .map_err(network_error)
    }

    /// Bind `listen`, enable mDNS with `discover` and retry pinned `peers`.
    /// Return the initial snapshot or a fixed failure.
    pub fn bootstrap(
        &mut self,
        listen: Option<String>,
        discover: bool,
        peers: Vec<String>,
    ) -> Result<NetworkView, String> {
        self.session
            .bootstrap(listen.as_deref(), discover, &peers)
            .map(network_view)
            .map_err(network_error)
    }

    /// Return exactly the authorized launch endpoints or a fixed archive error.
    pub fn startup_peers(&self) -> Result<Vec<String>, String> {
        self.session.startup_peers().map_err(network_error)
    }

    /// Record launch consent for `peers` and return the validated list or a fixed failure.
    pub fn set_startup_peers(&mut self, peers: Vec<String>) -> Result<Vec<String>, String> {
        self.session
            .set_startup_peers(&peers)
            .map_err(network_error)
    }

    /// Return trusted endpoints without dialing, or a fixed archive error.
    pub fn saved_peers(&self) -> Result<Vec<String>, String> {
        self.session.saved_peers().map_err(network_error)
    }

    /// Replace local `peers` while stopped. Return accepted endpoints or a fixed error.
    pub fn set_saved_peers(&mut self, peers: Vec<String>) -> Result<Vec<String>, String> {
        self.session.set_saved_peers(&peers).map_err(network_error)
    }

    /// Return a consistent diagnostic sample or a fixed archive or worker error.
    pub fn network_activity(&self) -> Result<ActivityView, String> {
        let data = self.session.network_activity().map_err(network_error)?;
        let stats = data.statistics;
        Ok(ActivityView {
            running: data.sync.running,
            connected: stats.connected,
            waiting: stats.waiting,
            active: data.sync.active,
            last_success: data.sync.last_success.map(|v| v.to_string()),
            last_error: stats.last_error.map(str::to_owned),
            received_blocks: stats.received_blocks.to_string(),
            sent_blocks: stats.sent_blocks.to_string(),
            received_bytes: stats.received_bytes.to_string(),
            sent_bytes: stats.sent_bytes.to_string(),
            retries: stats.retries.to_string(),
            peers: data
                .peers
                .into_iter()
                .map(|p| PeerView {
                    id: p.id,
                    connected: p.connected,
                    pinned: p.pinned,
                    routes: p.routes.into_iter().map(str::to_owned).collect(),
                })
                .collect(),
        })
    }

    /// Queue a change hint for the active listener. Return success or a fixed failure.
    pub fn refresh_network(&self) -> Result<(), String> {
        self.session.refresh_network().map_err(network_error)
    }

    /// Return listener state and connected count, or a fixed failure.
    pub fn network_status(&self) -> Result<NetworkView, String> {
        self.session
            .network_status()
            .map(network_view)
            .map_err(network_error)
    }

    /// Queue the pinned `address`. Return success on scheduling or a fixed failure.
    pub fn dial(&self, address: String) -> Result<(), String> {
        self.session.dial(&address).map_err(network_error)
    }

    /// Retry the pinned `address` until shutdown. Return success after scheduling.
    pub fn connect(&self, address: String) -> Result<(), String> {
        self.session.connect(&address).map_err(network_error)
    }

    /// Replace approved routes for a single peer with `peers`. Return acceptance or a fixed error.
    pub fn connect_routes(&self, peers: Vec<String>) -> Result<(), String> {
        self.session.connect_routes(&peers).map_err(network_error)
    }

    /// Join the active listener and return success or a closed archive error.
    pub fn stop_network(&mut self) -> Result<(), String> {
        self.session.stop_network().map_err(network_error)
    }
}

/// Canonical policy and whole-file cleanup counts for Dart.
pub struct HistoryView {
    /// Decimal day count or all.
    pub days: String,
    /// Number of verified segments removed.
    pub removed: String,
    /// Number of damaged or unknown expired segments retained.
    pub preserved: String,
}

/// Return the canonical Dart snapshot for a successful cleanup `report`.
fn history_view(report: v1::HistoryReport) -> HistoryView {
    HistoryView {
        days: report.days,
        removed: report.removed.to_string(),
        preserved: report.preserved.to_string(),
    }
}

/// Map `error` to the same fixed classification as the local process.
fn history_error(error: v1::HistoryError) -> String {
    match error {
        v1::HistoryError::Closed => "ARCHIVE_CLOSED",
        v1::HistoryError::InvalidDays => "INVALID_PARAMS",
        v1::HistoryError::Unavailable => "ARCHIVE_UNAVAILABLE",
    }
    .to_owned()
}

/// Retention belongs to the archive and never changes remote preferences.
impl Enrollment {
    /// Return the current history choice or a fixed failure without pruning.
    pub fn history_days(&self) -> Result<String, String> {
        self.session.history().map_err(history_error)
    }

    /// Apply confirmed `days` locally. Return cleanup counts or a fixed validation or storage error.
    pub fn set_history(&mut self, days: String) -> Result<HistoryView, String> {
        self.session
            .set_history(&days)
            .map(history_view)
            .map_err(history_error)
    }

    /// Enforce the saved selection and return this pass's counts or a fixed failure.
    pub fn maintain_history(&mut self) -> Result<HistoryView, String> {
        self.session
            .maintain_history()
            .map(history_view)
            .map_err(history_error)
    }
}
