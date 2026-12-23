//! Small, fixed-roster conversations carried by ordinary authenticated 0.2 records.
use super::messages::{Source, boundary, decode};
use super::{Message, MessageError, Session, hex};
use std::collections::BTreeSet;
use zeroize::Zeroizing;

/// An exact conversation identity. A name alone never authorizes a recipient.
#[derive(Clone, Debug, Ord, PartialOrd, Eq, PartialEq)]
pub struct Group {
    /// Case-sensitive, single-line UTF-8 name.
    pub name: String,
    /// Complete sorted roster including the active account.
    pub members: Vec<String>,
}

/// Device-local progress and draft namespace for a verified roster.
pub struct GroupActivity {
    /// Complete immutable roster and name.
    pub group: Group,
    /// Opaque local draft key, never a recipient or network identifier.
    pub local_id: String,
    /// Number of unacknowledged incoming copies, absent if progress is unavailable.
    pub unread: Option<u32>,
}

impl Group {
    /// Check canonical spelling, size and membership for the active account `owner`.
    /// Return a parameter error before opening or appending any message.
    fn validate(&self, owner: &str) -> Result<(), MessageError> {
        if self.name.is_empty()
            || self.name.len() > 64
            || self.name.trim() != self.name
            || self.name.chars().any(char::is_control)
            || !(3..=8).contains(&self.members.len())
            || !self.members.is_sorted_by(|a, b| a < b)
            || !self.members.iter().any(|id| id == owner)
        {
            return Err(MessageError::Params);
        }
        for id in &self.members {
            if hex(decode::<32>(id)?) != *id {
                return Err(MessageError::Params);
            }
        }
        Ok(())
    }

    /// Parse one readable `row` as a group copy for `owner`. Return the group and
    /// borrowed body only if both authenticated endpoints belong to the roster.
    pub(super) fn parse<'a>(row: &'a Message, owner: &str) -> Option<(Self, &'a str)> {
        let header = row.text.strip_prefix("lots:g1:")?;
        let (ids, rest) = header.split_once('\n')?;
        let (name, text) = rest.split_once('\n')?;
        if text.trim().is_empty() || row.account_id == owner || row.text.len() > 1024 {
            return None;
        }
        let group = Group {
            name: name.into(),
            members: ids.split(',').map(String::from).collect(),
        };
        group.validate(owner).ok()?;
        group
            .members
            .contains(&row.account_id)
            .then_some((group, text))
    }
}

impl Session {
    /// Send `text` to each other saved account in `group` with optional `nickname`.
    /// Return the number of committed copies. Validate every card before writing.
    /// On a write error earlier copies may persist. Never retry a batch automatically.
    pub fn send_group(
        &mut self,
        group: &Group,
        text: &str,
        nickname: Option<&str>,
    ) -> Result<u32, MessageError> {
        let owner = hex(self.account_id());
        group.validate(&owner)?;
        let payload = Zeroizing::new(format!(
            "lots:g1:{}\n{}\n{text}",
            group.members.join(","),
            group.name
        ));
        if text.trim().is_empty() || payload.len() > 1024 {
            return Err(MessageError::Text);
        }
        let cards = self.cards()?;
        let targets = group
            .members
            .iter()
            .filter(|id| **id != owner)
            .map(|id| cards.get(id).ok_or(MessageError::Card))
            .collect::<Result<Vec<_>, _>>()?;
        let mut count = 0;
        for card in targets {
            self.send_message(card, &payload, nickname)?;
            count += 1;
        }
        Ok(count)
    }

    /// Visit authenticated group rows newest first, skipping positions at or after
    /// `before`. Stop when `visit` returns false. Propagate archive and cursor errors.
    fn scan_groups(
        &self,
        before: Option<&str>,
        mut visit: impl FnMut(Group, Message) -> bool,
    ) -> Result<(), MessageError> {
        let owner = hex(self.account_id());
        let upper = before.map(boundary).transpose()?;
        for key in self.keys(None)? {
            if upper.is_some_and(|b| key >= b) {
                continue;
            }
            let Some(mut row) = self.message(key.2, key.1)? else {
                continue;
            };
            let Some((group, text)) = Group::parse(&row, &owner) else {
                continue;
            };
            if row.outgoing
                && group.members.iter().find(|id| **id != owner) != Some(&row.account_id)
            {
                continue;
            }
            row.text = text.to_owned();
            if !visit(group, row) {
                break;
            }
        }
        Ok(())
    }

    /// Return one activity summary per roster in latest activity order.
    /// Propagate archive failures without treating missing progress as zero.
    pub fn group_activity(&self) -> Result<Vec<GroupActivity>, MessageError> {
        let progress = self.reading().ok();
        let mut positions = std::collections::BTreeMap::new();
        let mut rows: Vec<GroupActivity> = Vec::new();
        self.scan_groups(None, |group, row| {
            let index = *positions.entry(group.clone()).or_insert_with(|| {
                let key = format!(
                    "lots:group-local:1\n{}\n{}",
                    group.members.join(","),
                    group.name
                );
                rows.push(GroupActivity {
                    group,
                    local_id: blake3::hash(key.as_bytes()).to_hex().to_string(),
                    unread: progress.as_ref().map(|_| 0),
                });
                rows.len() - 1
            });
            if !row.outgoing
                && let (Some(seen), Some(unread)) = (&progress, &mut rows[index].unread)
                && let Ok((_, number, journal)) = boundary(&row.cursor)
                && !seen.contains(journal, number)
            {
                *unread = unread.saturating_add(1);
            }
            true
        })?;
        Ok(rows)
    }

    /// Rebuild distinct group identities from readable history in newest activity
    /// order. Return an archive error instead of showing an incomplete snapshot.
    pub fn groups(&self) -> Result<Vec<Group>, MessageError> {
        let mut seen = BTreeSet::new();
        let mut rows = Vec::new();
        self.scan_groups(None, |group, _| {
            if seen.insert(group.clone()) {
                rows.push(group)
            }
            true
        })?;
        Ok(rows)
    }

    /// Return up to `limit` readable bodies for `group` before exclusive cursor
    /// `before`. Reject invalid identities, limits, cursors and inaccessible archives.
    pub fn group_messages(
        &self,
        group: &Group,
        before: Option<&str>,
        limit: u32,
    ) -> Result<Vec<Message>, MessageError> {
        group.validate(&hex(self.account_id()))?;
        if !(1..=50).contains(&limit) {
            return Err(MessageError::Params);
        }
        let mut rows = Vec::new();
        self.scan_groups(before, |identity, row| {
            if identity == *group {
                rows.push(row)
            }
            rows.len() < limit as usize
        })?;
        Ok(rows)
    }
}
