//! What the private Windows pipe is called. Pipes have one namespace for the whole computer: every
//! user can list the names, and whoever creates a name first has it. A name that others can work
//! out, or have seen before, lets them take it and keep the Core from listening. So each Core
//! makes up a new one when it starts and leaves it in the profile folder, which only this user can
//! read.
use crate::error::Result;
use crate::runtime::Profile;

const FILE: &str = "core.pipe";

/// A name nobody can guess, for the Core that is about to listen.
pub(super) fn fresh() -> Result<String> {
    let secret = crate::relation::model::random_id("pipe")?;
    Ok(secret.trim_prefix("pipe:").to_owned())
}
/// Tells this user's clients the name, once the pipe exists.
pub(super) fn publish(profile: &Profile, name: &str) -> Result<()> {
    profile.write_state(FILE, name)
}
/// The name the last Core left. None before the first one, and while a Core writes its own.
pub(super) fn published(profile: &Profile) -> Result<Option<String>> {
    let name = profile.read_state(FILE)?;
    Ok(name.filter(|name| {
        name.len() == 64
            && name
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_core_has_a_new_name_that_only_the_profile_tells() {
        let temporary = tempfile::tempdir().unwrap();
        let profile = Profile::new(temporary.path().join("profile")).unwrap();
        assert_eq!(published(&profile).unwrap(), None);
        let (first, second) = (fresh().unwrap(), fresh().unwrap());
        assert_ne!(first, second);
        assert!(!first.contains(&profile.fingerprint()));
        for name in [first, second] {
            publish(&profile, &name).unwrap();
            assert_eq!(published(&profile).unwrap(), Some(name));
        }
        // Half a name, or one that leads elsewhere, is none.
        for other in ["", "abc", r"..\other", &"g".repeat(64), &"a".repeat(65)] {
            publish(&profile, other).unwrap();
            assert_eq!(published(&profile).unwrap(), None, "{other:?}");
        }
    }
}
