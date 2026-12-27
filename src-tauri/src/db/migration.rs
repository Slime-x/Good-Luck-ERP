use std::path::Path;

use rusqlite::{Connection, TransactionBehavior, params};
use time::OffsetDateTime;

use super::{configure, revision, snapshot};
use crate::{
    Error, Result,
    calendar::{supported_dates, valid_saved_fiscal_boundary},
};

const APPLICATION_ID: u32 = 0x474C_4645;

pub(super) struct Migration {
    pub name: &'static str,
    pub sql: &'static str,
}

pub(super) const MIGRATIONS: &[Migration] = &[
    Migration {
        name: "foundation",
        sql: include_str!("../../migrations/0001_foundation.sql"),
    },
    Migration {
        name: "immutable_history",
        sql: include_str!("../../migrations/0002_immutable_history.sql"),
    },
    Migration {
        name: "master_data",
        sql: include_str!("../../migrations/0003_master_data.sql"),
    },
    Migration {
        name: "opening_inventory",
        sql: include_str!("../../migrations/0004_opening_inventory.sql"),
    },
    Migration {
        name: "production",
        sql: include_str!("../../migrations/0005_production.sql"),
    },
    Migration {
        name: "dispatch",
        sql: include_str!("../../migrations/0006_dispatch.sql"),
    },
    Migration {
        name: "customer_accounting",
        sql: include_str!("../../migrations/0007_customer_accounting.sql"),
    },
    Migration {
        name: "receipt_audit",
        sql: include_str!("../../migrations/0008_receipt_audit.sql"),
    },
    Migration {
        name: "receipt_metadata_corrections",
        sql: include_str!("../../migrations/0009_receipt_metadata_corrections.sql"),
    },
    Migration {
        name: "customer_returns",
        sql: include_str!("../../migrations/0010_customer_returns.sql"),
    },
    Migration {
        name: "department_wages",
        sql: include_str!("../../migrations/0011_department_wages.sql"),
    },
    Migration {
        name: "supplier_materials",
        sql: include_str!("../../migrations/0012_supplier_materials.sql"),
    },
    Migration {
        name: "dispatch_edits",
        sql: include_str!("../../migrations/0013_dispatch_edits.sql"),
    },
    Migration {
        name: "dispatch_allocations",
        sql: include_str!("../../migrations/0014_dispatch_allocations.sql"),
    },
    Migration {
        name: "return_reconciliation",
        sql: include_str!("../../migrations/0015_return_reconciliation.sql"),
    },
    Migration {
        name: "refund_corrections",
        sql: include_str!("../../migrations/0016_refund_corrections.sql"),
    },
    Migration {
        name: "customer_opening_reconciliation",
        sql: include_str!("../../migrations/0017_customer_opening_reconciliation.sql"),
    },
    Migration {
        name: "supplier_opening_reconciliation",
        sql: include_str!("../../migrations/0018_supplier_opening_reconciliation.sql"),
    },
    Migration {
        name: "dispatch_stock_reconciliation",
        sql: include_str!("../../migrations/0019_dispatch_stock_reconciliation.sql"),
    },
    Migration {
        name: "receipt_date_reconciliation",
        sql: include_str!("../../migrations/0020_receipt_date_reconciliation.sql"),
    },
    Migration {
        name: "historical_dispatch_posts",
        sql: include_str!("../../migrations/0021_historical_dispatch_posts.sql"),
    },
    Migration {
        name: "supplier_material_reconciliation",
        sql: include_str!("../../migrations/0022_supplier_material_reconciliation.sql"),
    },
];

pub(super) fn version(connection: &Connection) -> Result<u32> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|_| Error::UnsupportedDatabase)
}

type SchemaObject = (String, String, String, Option<String>);

fn schema(connection: &Connection) -> Result<Vec<SchemaObject>> {
    let mut query = connection
        .prepare("SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name")?;
    let rows = query.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn known_version(connection: &Connection, migrations: &[Migration]) -> Result<u32> {
    let application_id: u32 =
        connection.pragma_query_value(None, "application_id", |row| row.get(0))?;
    let current = version(connection)?;
    let objects = schema(connection)?;
    if current == 0 && application_id == 0 && objects.is_empty() {
        return Ok(0);
    }
    if application_id != APPLICATION_ID || current == 0 || current as usize > migrations.len() {
        return Err(Error::UnsupportedDatabase);
    }
    let expected = configure(Connection::open_in_memory()?)?;
    for migration in &migrations[..current as usize] {
        expected.execute_batch(migration.sql)?;
    }
    if objects != schema(&expected)? {
        return Err(Error::UnsupportedDatabase);
    }
    let mut query =
        connection.prepare("SELECT version, name FROM schema_migrations ORDER BY version")?;
    let installed = query.query_map([], |row| {
        Ok((row.get::<_, u32>(0)?, row.get::<_, String>(1)?))
    })?;
    let installed = installed.collect::<rusqlite::Result<Vec<_>>>()?;
    if installed.len() != current as usize
        || installed.iter().enumerate().any(|(index, (number, name))| {
            *number as usize != index + 1 || name != migrations[index].name
        })
    {
        return Err(Error::UnsupportedDatabase);
    }
    Ok(current)
}

pub(super) fn verify_integrity(connection: &Connection) -> Result<()> {
    let integrity: String =
        connection.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
    let mut keys = connection.prepare("PRAGMA foreign_key_check")?;
    if integrity != "ok" || keys.exists([])? {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}

fn verify_state(connection: &Connection) -> Result<()> {
    let revision = revision(connection)?;
    let (first, last) = supported_dates();
    let valid: bool = connection.query_row(
        "SELECT (SELECT count(*) FROM write_requests) = ?1
            AND coalesce((SELECT max(revision) FROM write_requests), 0) = ?1
            AND (SELECT count(*) FROM audit_log) = ?1
            AND EXISTS (SELECT 1 FROM fiscal_policies WHERE version = 1 AND start_month = 4 AND start_day = 1)
            AND NOT EXISTS (SELECT 1 FROM audit_log WHERE business_date < ?2 OR business_date > ?3)
            AND NOT EXISTS (
                SELECT 1 FROM posted_events AS e
                LEFT JOIN audit_log AS a ON a.revision = e.created_revision
                JOIN reference_counters AS c
                    ON c.prefix = e.prefix AND c.suffix = e.reference_suffix
                WHERE a.event_id IS NOT e.event_id
                    OR a.business_date IS NOT e.initial_business_date
                    OR a.action IS NOT (CASE WHEN e.reverses_event_id IS NULL THEN 'post' ELSE 'reverse' END)
                    OR c.last_number < e.reference_number
            )
            AND NOT EXISTS (
                SELECT 1 FROM fiscal_policies AS p
                LEFT JOIN audit_log AS a ON a.revision = p.created_revision
                WHERE p.version > 1 AND a.fiscal_policy_version IS NOT p.version
            )",
        params![revision, first.ad, last.ad], |row| row.get(0),
    )?;
    if !valid {
        return Err(Error::InvalidSnapshot);
    }
    let version = version(connection)?;
    if version >= 3 {
        super::master::verify_state(connection)?;
    }
    if version >= 4 {
        super::opening_inventory::verify_state(connection)?;
    }
    if version >= 5 {
        super::production::verify_state(connection)?;
    }
    if version >= 6 {
        super::dispatch::verify_state(connection)?;
    }
    if version >= 7 {
        super::accounting::verify_state(connection)?;
    }
    if version >= 10 {
        super::returns::verify(connection)?;
        super::dispatch::verify_cancellations(connection)?;
        super::accounting::verify_financial_corrections(connection)?;
    }
    if version >= 11 {
        super::wages::verify_state(connection)?;
    }
    if version >= 12 {
        super::suppliers::verify_state(connection)?;
    }
    let mut query = connection.prepare("SELECT start_month, start_day FROM fiscal_policies")?;
    let policies = query.query_map([], |row| Ok((row.get::<_, u32>(0)?, row.get::<_, u32>(1)?)))?;
    for policy in policies {
        let (month, day) = policy?;
        if !valid_saved_fiscal_boundary(month, day) {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}

pub(super) fn verify_image(connection: &Connection) -> Result<u32> {
    let version = known_version(connection, MIGRATIONS)?;
    if version == 0 {
        return Err(Error::InvalidSnapshot);
    }
    verify_integrity(connection)?;
    verify_state(connection)?;
    Ok(version)
}

pub(super) fn upgrade(
    connection: &mut Connection,
    backups: &Path,
    migrations: &[Migration],
) -> Result<()> {
    let from = known_version(connection, migrations)?;
    if from as usize == migrations.len() {
        return Ok(());
    }
    if from != 0 {
        verify_integrity(connection)?;
        verify_state(connection)?;
        snapshot::publish(connection, backups)?;
    }
    migrate(connection, from, migrations).map_err(|error| Error::MigrationFailed(Box::new(error)))
}

fn migrate(connection: &mut Connection, from: u32, migrations: &[Migration]) -> Result<()> {
    let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for (index, migration) in migrations.iter().enumerate().skip(from as usize) {
        tx.execute_batch(migration.sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, applied_at_utc) VALUES (?1, ?2, ?3)",
            params![
                index as u32 + 1,
                migration.name,
                super::timestamps::format_posted_at(OffsetDateTime::now_utc())
            ],
        )?;
    }
    tx.pragma_update(None, "application_id", APPLICATION_ID)?;
    tx.pragma_update(None, "user_version", migrations.len() as u32)?;
    verify_integrity(&tx)?;
    verify_state(&tx)?;
    tx.commit()?;
    Ok(())
}
