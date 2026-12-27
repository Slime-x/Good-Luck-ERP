use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Database, revision};
use crate::{
    Error, Result,
    calendar::{BusinessDate, valid_fiscal_boundary},
};

#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct ReferencePrefix(String);

impl ReferencePrefix {
    pub fn new(value: &str) -> Result<Self> {
        if !(1..=8).contains(&value.len()) || !value.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(Error::InvalidInput(
                "Use one to eight uppercase letters for a reference prefix.",
            ));
        }
        Ok(Self(value.to_owned()))
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiscalPolicy {
    pub version: String,
    pub start_month: u32,
    pub start_day: u32,
}

#[derive(Debug, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum EventAction {
    Post {
        prefix: ReferencePrefix,
    },
    Edit {
        event_id: Uuid,
        expected_revision: i64,
        reason: String,
    },
    Void {
        event_id: Uuid,
        expected_revision: i64,
        reason: String,
    },
    Reverse {
        event_id: Uuid,
        expected_revision: i64,
        reason: String,
    },
}

#[derive(Debug, Serialize)]
pub struct EventRequest<P> {
    pub request_id: Uuid,
    pub business_date: BusinessDate,
    pub allow_backdate: bool,
    pub action: EventAction,
    pub payload: P,
}

#[derive(Debug, PartialEq, Eq)]
pub struct EventIdentity {
    pub event_id: Uuid,
    pub sequence: i64,
    pub reference: String,
    pub reverses_event_id: Option<Uuid>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct WriteReceipt {
    pub revision: i64,
    pub event: Option<EventIdentity>,
    pub fiscal_policy_version: Option<i64>,
}

impl Database {
    pub fn fiscal_policy(&self) -> Result<FiscalPolicy> {
        let connection = self.connection()?;
        let (version, start_month, start_day) = latest_policy(&connection)?;
        Ok(FiscalPolicy {
            version: version.to_string(),
            start_month,
            start_day,
        })
    }

    pub fn change_fiscal_policy(
        &self,
        request_id: Uuid,
        expected_version: i64,
        month: u32,
        day: u32,
    ) -> Result<WriteReceipt> {
        self.write(
            request_id,
            &("fiscal_policy", expected_version, month, day),
            OffsetDateTime::now_utc,
            |tx, revision, _| {
                if !valid_fiscal_boundary(month, day) {
                    return Err(Error::InvalidInput(
                        "Choose a BS month and day present in every supported year.",
                    ));
                }
                let (current, _, _) = latest_policy(tx)?;
                if current != expected_version {
                    return Err(Error::StaleRevision);
                }
                let version = current.checked_add(1).ok_or(Error::Overflow)?;
                tx.execute(
                    "INSERT INTO fiscal_policies (version, start_month, start_day, created_revision)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![version, month, day, revision],
                )?;
                tx.execute(
                    "INSERT INTO audit_log (revision, action, fiscal_policy_version)
                     VALUES (?1, 'fiscal_policy', ?2)",
                    params![revision, version],
                )?;
                Ok(())
            },
        )
    }

    /// Validate and write module effects inside the same transaction as the event and its audit.
    /// P must serialize deterministically. The callback runs only for a new request.
    pub fn write_event<P: Serialize>(
        &self,
        request: &EventRequest<P>,
        apply_effects: impl FnOnce(&Transaction<'_>, &WriteReceipt, &EventRequest<P>) -> Result<()>,
    ) -> Result<WriteReceipt> {
        self.write_event_with_clock(request, OffsetDateTime::now_utc, apply_effects)
    }

    pub(super) fn preview_event<P, T>(
        &self,
        request: &EventRequest<P>,
        preview: impl FnOnce(&Transaction<'_>, &WriteReceipt) -> Result<T>,
    ) -> Result<T> {
        self.preview_event_with_id(request, None, preview)
    }

    pub(super) fn preview_event_with_id<P, T>(
        &self,
        request: &EventRequest<P>,
        event_id: Option<Uuid>,
        preview: impl FnOnce(&Transaction<'_>, &WriteReceipt) -> Result<T>,
    ) -> Result<T> {
        let mut conn = self.connection()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = OffsetDateTime::now_utc();
        request.business_date.validate_posting(now, true)?;
        let next = revision(&tx)?.checked_add(1).ok_or(Error::Overflow)?;
        tx.execute(
            "INSERT INTO write_requests (revision, request_id, fingerprint, posted_at_utc)
             VALUES (?1, ?2, zeroblob(32), ?3)",
            params![
                next,
                Uuid::new_v4().to_string(),
                super::timestamps::format_posted_at(now)
            ],
        )?;
        append_event_with_id(&tx, next, request, event_id)?;
        let result = preview(&tx, &receipt(&tx, next)?)?;
        tx.rollback()?;
        Ok(result)
    }

    pub(super) fn write_event_with_clock<P: Serialize>(
        &self,
        request: &EventRequest<P>,
        clock: impl FnOnce() -> OffsetDateTime,
        apply_effects: impl FnOnce(&Transaction<'_>, &WriteReceipt, &EventRequest<P>) -> Result<()>,
    ) -> Result<WriteReceipt> {
        self.write(
            request.request_id,
            &("event", request),
            clock,
            |tx, revision, now| {
                request
                    .business_date
                    .validate_posting(now, request.allow_backdate)?;
                append_event(tx, revision, request)?;
                let receipt = receipt(tx, revision)?;
                apply_effects(tx, &receipt, request)
            },
        )
    }

    fn write(
        &self,
        request_id: Uuid,
        input: &impl Serialize,
        clock: impl FnOnce() -> OffsetDateTime,
        apply: impl FnOnce(&Transaction<'_>, i64, OffsetDateTime) -> Result<()>,
    ) -> Result<WriteReceipt> {
        self.write_and_read(request_id, input, clock, apply, receipt)
    }

    pub(super) fn write_and_read<T>(
        &self,
        request_id: Uuid,
        input: &impl Serialize,
        clock: impl FnOnce() -> OffsetDateTime,
        apply: impl FnOnce(&Transaction<'_>, i64, OffsetDateTime) -> Result<()>,
        read_result: impl FnOnce(&Connection, i64) -> Result<T>,
    ) -> Result<T> {
        if request_id.is_nil() {
            return Err(Error::InvalidInput("A nonzero request ID is required."));
        }
        let fingerprint = fingerprint(input)?;
        let mut conn = self.connection()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let request_id = request_id.to_string();
        let existing = tx
            .query_row(
                "SELECT revision, fingerprint FROM write_requests WHERE request_id = ?1",
                [&request_id],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?)),
            )
            .optional()?;
        if let Some((revision, previous)) = existing {
            if previous != fingerprint[..] {
                return Err(Error::RequestConflict);
            }
            return read_result(&tx, revision);
        }

        let now = clock();
        let next = revision(&tx)?.checked_add(1).ok_or(Error::Overflow)?;
        tx.execute(
            "INSERT INTO write_requests (revision, request_id, fingerprint, posted_at_utc)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                next,
                request_id,
                &fingerprint[..],
                super::timestamps::format_posted_at(now)
            ],
        )?;
        apply(&tx, next, now)?;
        tx.execute(
            "UPDATE data_state SET revision = ?1 WHERE singleton = 1",
            [next],
        )?;
        let result = read_result(&tx, next)?;
        tx.commit()?;
        self.artifacts.notify_committed();
        Ok(result)
    }
}

pub(super) fn latest_policy(conn: &Connection) -> Result<(i64, u32, u32)> {
    Ok(conn.query_row(
        "SELECT version, start_month, start_day FROM fiscal_policies ORDER BY version DESC LIMIT 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?)
}

fn allocate_reference(tx: &Transaction<'_>, prefix: &str, year: i32) -> Result<i64> {
    let suffix = year % 100;
    let last: Option<i64> = tx
        .query_row(
            "SELECT last_number FROM reference_counters WHERE prefix = ?1 AND suffix = ?2",
            params![prefix, suffix],
            |row| row.get(0),
        )
        .optional()?;
    let next = last.unwrap_or(0).checked_add(1).ok_or(Error::Overflow)?;
    tx.execute(
        "INSERT INTO reference_counters (prefix, suffix, last_number) VALUES (?1, ?2, ?3)
         ON CONFLICT (prefix, suffix) DO UPDATE SET last_number = excluded.last_number",
        params![prefix, suffix, next],
    )?;
    Ok(next)
}

fn insert_event(
    tx: &Transaction<'_>,
    prefix: &str,
    date: BusinessDate,
    revision: i64,
    target: Option<Uuid>,
    id: Option<Uuid>,
) -> Result<Uuid> {
    let (policy, month, day) = latest_policy(tx)?;
    let year = date.fiscal_start_year(month, day)?;
    let next = allocate_reference(tx, prefix, year)?;
    let uuid = id.unwrap_or_else(Uuid::new_v4);
    let sequence: i64 = tx.query_row(
        "SELECT coalesce(max(sequence), 0) FROM posted_events",
        [],
        |row| row.get(0),
    )?;
    let sequence = sequence.checked_add(1).ok_or(Error::Overflow)?;
    let inserted = tx.execute(
        "INSERT INTO posted_events
            (sequence, event_id, prefix, fiscal_policy_version, fiscal_year, reference_number,
             initial_business_date, created_revision, reverses_event_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            sequence,
            uuid.to_string(),
            prefix,
            policy,
            year,
            next,
            date.to_string(),
            revision,
            target.map(|id| id.to_string())
        ],
    );
    match inserted {
        Err(rusqlite::Error::SqliteFailure(error, _))
            if error.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            Err(Error::ReferenceConflict)
        }
        other => {
            other?;
            Ok(uuid)
        }
    }
}

pub(super) fn correction_reason(reason: &str) -> Result<&str> {
    let reason = reason.trim();
    if !(1..=500).contains(&reason.chars().count()) || reason.contains('\0') {
        return Err(Error::InvalidInput(
            "Enter a reason of 1 to 500 characters.",
        ));
    }
    Ok(reason)
}

fn correction_target(
    tx: &Transaction<'_>,
    id: Uuid,
    expected: i64,
    reason: &str,
) -> Result<String> {
    correction_reason(reason)?;
    let row = tx
        .query_row(
            "SELECT p.prefix, a.action, a.revision,
                EXISTS (SELECT 1 FROM posted_events WHERE reverses_event_id = p.event_id)
         FROM posted_events AS p JOIN audit_log AS a ON a.event_id = p.event_id
         WHERE p.event_id = ?1 ORDER BY a.revision DESC LIMIT 1",
            [id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            },
        )
        .optional()?;
    let (prefix, action, latest, reversed) = row.ok_or(Error::EventUnavailable)?;
    if action == "void" || reversed {
        return Err(Error::EventUnavailable);
    }
    if latest != expected {
        return Err(Error::StaleRevision);
    }
    Ok(prefix)
}

pub(super) fn fingerprint(input: &impl Serialize) -> Result<[u8; 32]> {
    Ok(Sha256::digest(serde_json::to_vec(input)?).into())
}

pub(super) fn append_event<P>(
    tx: &Transaction<'_>,
    revision: i64,
    request: &EventRequest<P>,
) -> Result<()> {
    append_event_with_id(tx, revision, request, None)
}

pub(super) fn append_event_with_id<P>(
    tx: &Transaction<'_>,
    revision: i64,
    request: &EventRequest<P>,
    id: Option<Uuid>,
) -> Result<()> {
    let date = request.business_date;
    let (event, action, reason) = match &request.action {
        EventAction::Post { prefix } => (
            insert_event(tx, &prefix.0, date, revision, None, id)?,
            "post",
            None,
        ),
        EventAction::Edit {
            event_id,
            expected_revision,
            reason,
        } => {
            correction_target(tx, *event_id, *expected_revision, reason)?;
            (*event_id, "edit", Some(reason.trim()))
        }
        EventAction::Void {
            event_id,
            expected_revision,
            reason,
        } => {
            correction_target(tx, *event_id, *expected_revision, reason)?;
            (*event_id, "void", Some(reason.trim()))
        }
        EventAction::Reverse {
            event_id,
            expected_revision,
            reason,
        } => {
            let prefix = correction_target(tx, *event_id, *expected_revision, reason)?;
            (
                insert_event(tx, &prefix, date, revision, Some(*event_id), None)?,
                "reverse",
                Some(reason.trim()),
            )
        }
    };
    tx.execute(
        "INSERT INTO audit_log (revision, action, event_id, business_date, reason)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            revision,
            action,
            event.to_string(),
            date.to_string(),
            reason
        ],
    )?;
    Ok(())
}

pub(super) fn receipt(conn: &Connection, revision: i64) -> Result<WriteReceipt> {
    let (id, sequence, reference, reverses, fiscal_policy_version) = conn.query_row(
        "SELECT p.event_id, p.sequence, p.reference, p.reverses_event_id, a.fiscal_policy_version
         FROM audit_log AS a LEFT JOIN posted_events AS p ON p.event_id = a.event_id
         WHERE a.revision = ?1",
        [revision],
        |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<i64>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<i64>>(4)?,
            ))
        },
    )?;
    let event = match (id, sequence, reference) {
        (Some(id), Some(sequence), Some(reference)) => Some(EventIdentity {
            event_id: Uuid::parse_str(&id).map_err(|_| Error::Storage)?,
            sequence,
            reference,
            reverses_event_id: reverses
                .as_deref()
                .map(Uuid::parse_str)
                .transpose()
                .map_err(|_| Error::Storage)?,
        }),
        (None, None, None) if fiscal_policy_version.is_some() => None,
        _ => return Err(Error::Storage),
    };
    Ok(WriteReceipt {
        revision,
        event,
        fiscal_policy_version,
    })
}
