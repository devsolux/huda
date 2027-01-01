//! A profile of an earlier Huda through the real helper: refused unchanged, upgraded on request.
//! It needs no secret store, no port and no Core that stays.
use huda::runtime::Profile;
use huda::storage::{APPLICATION_ID, MIGRATIONS, SCHEMA_VERSION, UPGRADE_REQUIRED_EXIT};
use serde_json::Value;
use std::process::{Command, Output};

fn huda(profile: &Profile, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_huda"))
        .arg("--profile")
        .arg(profile.directory())
        .args(arguments)
        .output()
        .unwrap()
}

#[test]
fn an_earlier_profile_is_refused_until_huda_upgrade() {
    let directory = tempfile::tempdir().unwrap();
    let profile = Profile::new(directory.path().join("profile")).unwrap();
    // The helper that made schema 1 is gone, so its database is built from its own step.
    drop(huda::storage::Store::open(profile.clone()).unwrap());
    std::fs::write(profile.database(), b"").unwrap();
    let database = rusqlite::Connection::open(profile.database()).unwrap();
    database.execute_batch(MIGRATIONS[0]).unwrap();
    for (name, value) in [("application_id", APPLICATION_ID), ("user_version", 1)] {
        database.pragma_update(None, name, value).unwrap();
    }
    drop(database);
    let before = std::fs::read(profile.database()).unwrap();

    for refused in [&["core", "--idle-seconds", "1"][..], &["init"]] {
        let output = huda(&profile, refused);
        assert_eq!(
            output.status.code(),
            Some(UPGRADE_REQUIRED_EXIT.into()),
            "{refused:?}"
        );
        let reason = String::from_utf8(output.stderr).unwrap();
        assert!(reason.contains("DB_UPGRADE_REQUIRED"), "{reason}");
        assert!(reason.contains("huda upgrade"), "{reason}");
    }
    assert!(before == std::fs::read(profile.database()).unwrap());

    let output = huda(&profile, &["upgrade"]);
    assert!(output.status.success());
    let done: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(done["schema"]["from"], 1);
    assert_eq!(done["schema"]["to"], SCHEMA_VERSION);
    let backup = done["schema"]["backup"].as_str().unwrap();
    assert!(profile.directory().join(backup).is_file());

    // Without principals the Core still stops, now for that reason and not for its schema.
    let output = huda(&profile, &["core", "--idle-seconds", "1"]);
    let reason = String::from_utf8(output.stderr).unwrap();
    assert!(reason.contains("AUTH_REQUIRED"), "{reason}");
}
