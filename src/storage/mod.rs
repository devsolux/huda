//! The only authoritative connection is retained by Store under the application mutex.
use crate::error::{Error, Result, require};
use crate::relation::{Caller, now_ms};
use crate::runtime::{Profile, profile::Lease};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior};
use std::path::Path;

mod schema;
pub use schema::{
    APPLICATION_ID, MIGRATIONS, SCHEMA_VERSION, UPGRADE_REQUIRED, UPGRADE_REQUIRED_EXIT, Upgraded,
    upgrade, upgrade_required,
};

pub struct Store {
    pub(crate) conn: Connection,
    pub(crate) profile: Profile,
    _lease: Lease,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct Epochs {
    pub policy: u64,
    pub registry: u64,
    pub offline: bool,
}
impl Store {
    pub fn open(profile: Profile) -> Result<Self> {
        let lease = profile.acquire()?;
        let is_new = profile.reserve_database()?;
        if !is_new {
            let reader=open_reader_path(&profile.database()).map_err(|error|if matches!(error.code.as_str(),"DB_INCOMPATIBLE"|UPGRADE_REQUIRED) {error}else{Error::new("READ_ONLY_RECOVERY","Existing database could not be read safely; no repair or wipe was attempted")})?;
            integrity(&reader)?;
        }
        let conn = open_writer(&profile.database())?;
        // Schema/history are never inferred from a filename or repaired by dropping tables.
        if is_new {
            conn.execute_batch("BEGIN IMMEDIATE;")?;
            if let Err(e) = schema::apply(&conn, 0).and_then(|_| conn.execute_batch("COMMIT;")) {
                let _ = conn.execute_batch("ROLLBACK;");
                return Err(e.into());
            }
        }
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH, 16_777_216)?;
        conn.set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_SQL_LENGTH, 131_072)?;
        let mut store = Self {
            conn,
            profile,
            _lease: lease,
        };
        store.bootstrap_types()?;
        store.recover_jobs()?;
        Ok(store)
    }
    pub fn open_reader(&self) -> Result<Connection> {
        open_reader_path(&self.profile.database())
    }
    pub fn epochs(&self) -> Result<Epochs> {
        read_epochs(&self.conn)
    }
    pub(crate) fn begin(&mut self, caller: &Caller, epoch: u64) -> Result<Transaction<'_>> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        recheck(&tx, caller, epoch)?;
        Ok(tx)
    }
    /// A write transaction whose policy-epoch check its caller makes after an idempotent replay.
    pub(crate) fn begin_unpinned(&mut self, caller: &Caller) -> Result<Transaction<'_>> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        recheck_caller(&tx, caller)?;
        Ok(tx)
    }
    pub fn backup(&self, caller: &Caller, filename: &str) -> Result<String> {
        caller.require("admin")?;
        require(
            filename
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                && !filename.is_empty()
                && filename.len() <= 80,
            "INVALID_INPUT",
            "Backup name must be a simple basename",
        )?;
        let name = format!("backup-{filename}.db");
        let path = self.profile.directory().join(&name);
        require(!path.exists(), "VERSION_CONFLICT", "Backup already exists")?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        copy(&self.conn, &path, || {
            caller.check()?;
            require(
                std::time::Instant::now() < deadline,
                "DEADLINE_EXCEEDED",
                "Backup deadline exceeded; incomplete backup retained for diagnosis",
            )
        })?;
        Ok(name)
    }
    fn recover_jobs(&mut self) -> Result<()> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("UPDATE jobs SET state='failed',version=version+1,updated_at=?1,report_json=json_set(report_json,'$.stop_reason','core_restarted','$.publication_may_have_committed',json('true')) WHERE state IN ('queued','running')",rusqlite::params![now_ms()])?;
        tx.commit()?;
        Ok(())
    }
}
fn open_writer(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(std::time::Duration::from_secs(3))?;
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA mmap_size=0;")?;
    Ok(conn)
}
/// Copies the database into a new private file, never over an existing one, and checks the copy.
/// `proceed` runs before every step and ends the copy with its error.
fn copy(conn: &Connection, path: &Path, proceed: impl Fn() -> Result<()>) -> Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    let mut destination = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    {
        let backup = rusqlite::backup::Backup::new(conn, &mut destination)?;
        loop {
            proceed()?;
            match backup.step(128)? {
                rusqlite::backup::StepResult::Done => break,
                rusqlite::backup::StepResult::Busy | rusqlite::backup::StepResult::Locked => {
                    std::thread::sleep(std::time::Duration::from_millis(25))
                }
                _ => {}
            }
        }
    }
    integrity(&destination)?;
    drop(destination);
    file.sync_all()?;
    Ok(())
}
/// A reader of the current schema. An older one needs an explicit upgrade first.
pub(crate) fn open_reader_path(path: &Path) -> Result<Connection> {
    let conn = open_read_only(path)?;
    if schema::version(&conn)? < SCHEMA_VERSION {
        return Err(upgrade_required());
    }
    Ok(conn)
}
fn open_read_only(path: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.execute_batch("PRAGMA query_only=ON; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=3000; PRAGMA mmap_size=0;")?;
    Ok(conn)
}
pub(crate) fn integrity(conn: &Connection) -> Result<()> {
    let check: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let foreign_keys: bool = conn.prepare("PRAGMA foreign_key_check")?.exists([])?;
    require(
        check == "ok" && !foreign_keys,
        "READ_ONLY_RECOVERY",
        "Database integrity check failed; no automatic repair or deletion is allowed",
    )
}
pub(crate) fn read_epochs(conn: &Connection) -> Result<Epochs> {
    Ok(conn.query_row(
        "SELECT policy_epoch,registry_epoch,offline FROM system_meta WHERE singleton=1",
        [],
        |r| {
            Ok(Epochs {
                policy: r.get(0)?,
                registry: r.get(1)?,
                offline: r.get(2)?,
            })
        },
    )?)
}
pub(crate) fn recheck(conn: &Connection, caller: &Caller, epoch: u64) -> Result<()> {
    caller.check()?;
    let current = read_epochs(conn)?;
    require(
        current.policy == epoch,
        "POLICY_CHANGED",
        "Policy changed; start a new operation",
    )?;
    recheck_caller(conn, caller)
}
/// Cancellation and revocation only; for reads that do not depend on the policy epoch.
pub(crate) fn recheck_caller(conn: &Connection, caller: &Caller) -> Result<()> {
    caller.check()?;
    let enabled: bool = conn
        .query_row(
            "SELECT enabled FROM principals WHERE actor=?1",
            [&caller.actor],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(false);
    require(enabled, "PERMISSION_DENIED", "Caller has been revoked")
}
pub(crate) fn tick(conn: &Connection) -> Result<u64> {
    conn.execute(
        "UPDATE system_meta SET tx_tick=tx_tick+1 WHERE singleton=1",
        [],
    )?;
    Ok(conn.query_row(
        "SELECT tx_tick FROM system_meta WHERE singleton=1",
        [],
        |r| r.get(0),
    )?)
}
pub(crate) fn audit(
    conn: &Connection,
    tick: u64,
    caller: &Caller,
    kind: &str,
    target: &str,
) -> Result<()> {
    audit_as(conn, tick, &caller.actor, kind, target)
}
/// An audit event for an actor that is not an authenticated caller, such as local recovery.
pub(crate) fn audit_as(
    conn: &Connection,
    tick: u64,
    actor: &str,
    kind: &str,
    target: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO write_events(event_id,tx_tick,actor,kind,target_id) VALUES(?1,?2,?3,?4,?5)",
        rusqlite::params![
            crate::relation::stable_id("op", &(tick, actor, kind, target))?,
            tick,
            actor,
            kind,
            target
        ],
    )?;
    Ok(())
}
