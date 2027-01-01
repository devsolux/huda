//! The authority schema, and the explicit step that brings an older database to it.
use super::{audit_as, copy, integrity, open_read_only, open_writer, tick};
use crate::error::{Error, Result, require};
use crate::relation::now_ms;
use crate::runtime::{Profile, auth::LOCAL_OPERATOR};
use rusqlite::{Connection, TransactionBehavior};

pub const APPLICATION_ID: i32 = 0x48554441; // "HUDA"
/// One step per schema version: step N turns schema N-1 into schema N. A new database runs them
/// all. A step that was released never changes; the next change of the schema is a new step.
pub const MIGRATIONS: [&str; 4] = [
    include_str!("../../migrations/0001_authority.sql"),
    include_str!("../../migrations/0002_relation_lookup.sql"),
    include_str!("../../migrations/0003_storage_growth.sql"),
    include_str!("../../migrations/0004_label_sources.sql"),
];
pub const SCHEMA_VERSION: i32 = MIGRATIONS.len() as i32;

/// The error code of a database that an earlier Huda made. Only an explicit `upgrade` changes it.
pub const UPGRADE_REQUIRED: &str = "DB_UPGRADE_REQUIRED";
/// How a helper that stopped with `UPGRADE_REQUIRED` exits, so the client that started it in the
/// background, without reading its output, can say so.
pub const UPGRADE_REQUIRED_EXIT: u8 = 3;

pub fn upgrade_required() -> Error {
    Error::new(
        UPGRADE_REQUIRED,
        "An earlier Huda made this profile, and nothing was changed. Upgrade it with huda upgrade, or with Upgrade Profile in the desktop; both keep a backup",
    )
}

/// Runs every step after schema `from`, which is 0 for a new database, in the caller's transaction.
pub(super) fn apply(conn: &Connection, from: i32) -> rusqlite::Result<()> {
    for step in MIGRATIONS.iter().skip(from as usize) {
        conn.execute_batch(step)?;
    }
    conn.pragma_update(None, "application_id", APPLICATION_ID)?;
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)
}

/// The schema of a Huda database that this build can read or upgrade.
pub(super) fn version(conn: &Connection) -> Result<i32> {
    let application: i32 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
    let version: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    require(
        application == APPLICATION_ID && (1..=SCHEMA_VERSION).contains(&version),
        "DB_INCOMPATIBLE",
        "Database identity/version is incompatible; it was not modified",
    )?;
    Ok(version)
}

/// What `upgrade` did. Without a backup there was nothing to do.
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
pub struct Upgraded {
    pub from: i32,
    pub to: i32,
    /// The copy of the database as it was, in the profile's folder.
    pub backup: Option<String>,
}

/// Brings an existing profile to this build's schema, only ever on an explicit request and under
/// the Core lease. The database is copied beside itself and the copy checked before anything
/// changes. Every step then runs in one transaction, so a failure leaves the old schema.
pub fn upgrade(profile: &Profile) -> Result<Upgraded> {
    let _lease = profile.acquire()?;
    profile.check_database()?;
    let path = profile.database();
    let used = std::fs::metadata(&path).is_ok_and(|file| file.len() > 0);
    require(
        used,
        "NOT_FOUND",
        "This profile has no database to upgrade; create one with huda init",
    )?;
    let from = {
        let reader = open_read_only(&path)?;
        let from = version(&reader)?;
        integrity(&reader)?;
        from
    };
    let mut done = Upgraded {
        from,
        to: SCHEMA_VERSION,
        backup: None,
    };
    if from == SCHEMA_VERSION {
        return Ok(done);
    }
    let mut conn = open_writer(&path)?;
    let name = format!("backup-schema-{from}-{}.db", now_ms());
    let backup = profile.directory().join(&name);
    copy(&conn, &backup, || Ok(())).inspect_err(|_| {
        // A half-written copy must not pass for a backup.
        let _ = std::fs::remove_file(&backup);
    })?;
    done.backup = Some(name);
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    apply(&tx, from)?;
    let t = tick(&tx)?;
    let target = format!("schema:{from}-{SCHEMA_VERSION}");
    audit_as(&tx, t, LOCAL_OPERATOR, "upgrade_schema", &target)?;
    integrity(&tx)?;
    tx.commit()?;
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;

    const CAPTURES: [&str; 2] = [r#"{"text":"ä"}"#, r#"{"text":"two"}"#];
    const PROPOSAL: &str = r#"{"type":"unknown"}"#;
    const RESULT: &str = r#"{"generation":1}"#;
    fn published_bytes() -> u64 {
        let captures: usize = CAPTURES.iter().map(|capture| capture.len()).sum();
        (captures + PROPOSAL.len() + RESULT.len()) as u64
    }

    /// A profile as an earlier Huda left it at schema `at`: two principals, one entity, and what
    /// `owner` published from one source.
    fn made_by_schema(at: i32) -> (tempfile::TempDir, Profile) {
        let directory = tempfile::tempdir().unwrap();
        let profile = Profile::new(directory.path().join("profile")).unwrap();
        assert!(profile.reserve_database().unwrap());
        let conn = open_writer(&profile.database()).unwrap();
        for step in &MIGRATIONS[..at as usize] {
            conn.execute_batch(step).unwrap();
        }
        conn.pragma_update(None, "application_id", APPLICATION_ID)
            .unwrap();
        conn.pragma_update(None, "user_version", at).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        conn.execute_batch(
            "INSERT INTO principals(actor,token_hash,read_scopes_json,write_scopes_json,permissions_json,enabled,version) VALUES('owner','hash','[\"local\"]','[\"local\"]','[\"read\"]',1,1),('mcp','other','[\"local\"]','[\"local\"]','[\"read\"]',1,1);
             INSERT INTO entities VALUES('entity:a','demo','concept','a',1);
             INSERT INTO entity_labels(entity_id,scope,label,actor,tx_tick) VALUES('entity:a','local','A','owner',1);",
        )
        .unwrap();
        conn.execute_batch("INSERT INTO sources VALUES('src','owner','local','{}',2,'2',0);")
            .unwrap();
        conn.execute(
            "INSERT INTO relation_proposals VALUES('p','owner','local','src','type_unknown',?1,2)",
            [PROPOSAL],
        )
        .unwrap();
        // The results of direct assertions are no publication of a source.
        for (key, result) in [("ingest:1", RESULT), ("assert:1", r#"{"direct":true}"#)] {
            conn.execute(
                "INSERT INTO write_requests VALUES('owner',?1,'hash',?2)",
                [key, result],
            )
            .unwrap();
        }
        for (tick, capture) in (2..).zip(CAPTURES) {
            conn.execute(
                "INSERT INTO source_revisions(source_key,generation,revision,sha256,capture_json,tx_tick) VALUES('src',?1-1,?1,'hash',?2,?1)",
                rusqlite::params![tick, capture],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO write_events VALUES(?1,?1,'owner','publish_source','src')",
                [tick],
            )
            .unwrap();
        }
        // Since schema 3 a publication counts what it stores.
        if at >= 3 {
            conn.execute(
                "UPDATE principals SET stored_bytes=?1 WHERE actor='owner'",
                [published_bytes()],
            )
            .unwrap();
        }
        drop(conn);
        (directory, profile)
    }
    fn objects(path: &std::path::Path) -> Vec<(String, String)> {
        let conn = open_read_only(path).unwrap();
        let mut statement = conn
            .prepare("SELECT name,sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY name")
            .unwrap();
        let rows = statement
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }

    #[test]
    fn an_older_profile_is_refused_unchanged_until_it_is_upgraded() {
        for at in 1..SCHEMA_VERSION {
            let (_directory, profile) = made_by_schema(at);
            let before = std::fs::read(profile.database()).unwrap();
            let error = Store::open(profile.clone()).err().unwrap();
            assert_eq!(error.code, UPGRADE_REQUIRED);
            assert!(error.message.contains("huda upgrade"), "{error}");
            assert!(before == std::fs::read(profile.database()).unwrap());
        }
    }

    #[test]
    fn an_upgrade_keeps_a_backup_and_every_row_and_ends_at_the_schema_of_a_new_profile() {
        let (_new, new) = made_by_schema(1);
        std::fs::remove_file(new.database()).unwrap();
        drop(Store::open(new.clone()).unwrap());
        for at in 1..SCHEMA_VERSION {
            let (_directory, profile) = made_by_schema(at);
            let done = upgrade(&profile).unwrap();
            assert_eq!((done.from, done.to), (at, SCHEMA_VERSION));
            assert_eq!(objects(&profile.database()), objects(&new.database()));

            let backup = profile.directory().join(done.backup.unwrap());
            let copy = open_read_only(&backup).unwrap();
            assert_eq!(version(&copy).unwrap(), at);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&backup).unwrap().permissions().mode();
                assert_eq!(mode & 0o777, 0o600);
            }

            let mut store = Store::open(profile.clone()).unwrap();
            assert!(store.has_principals().unwrap());
            let label: String = store
                .conn
                .query_row("SELECT label FROM entity_labels", [], |r| r.get(0))
                .unwrap();
            assert_eq!(label, "A");
            // A name that was shown before is still shown.
            let owner = crate::relation::Caller {
                actor: "owner".into(),
                read_scopes: ["local".into()].into(),
                write_scopes: [].into(),
                permissions: ["read".into()].into(),
                deadline_ms: crate::relation::now_ms() + 30_000,
                cancelled: Default::default(),
            };
            assert_eq!(store.visible_entities(&owner).unwrap()[0].labels, ["A"]);
            // What was published before counts toward the quota of whoever published it.
            let used = |actor: &str| store.storage_usage(actor).unwrap().stored_bytes;
            assert_eq!((used("owner"), used("mcp")), (published_bytes(), 0));
            let actor: String = store
                .conn
                .query_row(
                    "SELECT actor FROM write_events WHERE kind='upgrade_schema'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(actor, LOCAL_OPERATOR);
            drop(store);

            let again = upgrade(&profile).unwrap();
            assert_eq!((again.from, again.backup), (SCHEMA_VERSION, None));
        }
    }

    #[test]
    fn an_upgrade_that_fails_changes_nothing() {
        let (_directory, profile) = made_by_schema(1);
        let conn = open_writer(&profile.database()).unwrap();
        // The step cannot create its index: the name is taken.
        conn.execute_batch("CREATE INDEX assertion_relation ON relations(type_name);")
            .unwrap();
        drop(conn);
        assert_eq!(upgrade(&profile).unwrap_err().code, "STORAGE_ERROR");
        let reader = open_read_only(&profile.database()).unwrap();
        assert_eq!(version(&reader).unwrap(), 1);
        integrity(&reader).unwrap();
    }

    #[test]
    fn only_a_known_huda_database_is_upgraded_and_only_while_no_core_serves_it() {
        let directory = tempfile::tempdir().unwrap();
        let empty = Profile::new(directory.path().join("profile")).unwrap();
        assert_eq!(upgrade(&empty).unwrap_err().code, "NOT_FOUND");
        assert!(!empty.database().exists());

        let (_directory, profile) = made_by_schema(1);
        let conn = open_writer(&profile.database()).unwrap();
        for (application, schema) in [(APPLICATION_ID, SCHEMA_VERSION + 1), (7, 1)] {
            conn.pragma_update(None, "application_id", application)
                .unwrap();
            conn.pragma_update(None, "user_version", schema).unwrap();
            assert_eq!(upgrade(&profile).unwrap_err().code, "DB_INCOMPATIBLE");
        }
        let lease = profile.acquire().unwrap();
        assert_eq!(upgrade(&profile).unwrap_err().code, "CORE_UNAVAILABLE");
        drop(lease);
    }
}
