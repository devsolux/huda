//! The helper is a fixed sibling, never an executable supplied by a prompt or PATH.
use crate::error::{Error, Result, require};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn executable() -> Result<PathBuf> {
    sibling(&std::env::current_exe()?)
}

/// The helper as a real path, for a configuration that outlives this process. Started through a
/// link, this process finds the helper beside the file the link points at. From an AppImage it is
/// the AppImage, which hands the helper's arguments on to it (packaging/linux/AppRun).
pub fn real_executable() -> Result<PathBuf> {
    let current = std::env::current_exe()?.canonicalize()?;
    let helper = sibling(&current)?;
    Ok(app_image(&current).unwrap_or(helper))
}

/// The AppImage that `current`, this process's executable, was started from. Its content is only
/// there while it runs, so whatever has to start Huda later needs the AppImage's own path.
pub fn app_image(current: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        app_image_in(
            current,
            std::env::var_os("APPDIR").map(PathBuf::from),
            std::env::var_os("APPIMAGE").map(PathBuf::from),
        )
    } else {
        None
    }
}

/// Every child of an AppImage inherits both variables, so they only count for an executable in
/// that AppImage's content: a Huda started from another AppImage's terminal is not that AppImage.
fn app_image_in(
    current: &Path,
    content: Option<PathBuf>,
    image: Option<PathBuf>,
) -> Option<PathBuf> {
    let content = content?.canonicalize().ok()?;
    image.filter(|image| current.starts_with(content) && image.is_absolute() && image.is_file())
}

fn sibling(current: &Path) -> Result<PathBuf> {
    let name = if cfg!(windows) { "huda.exe" } else { "huda" };
    let path = current.with_file_name(name);
    let metadata = std::fs::symlink_metadata(&path).map_err(|_| {
        Error::new(
            "CORE_UNAVAILABLE",
            "The packaged huda helper is missing beside the desktop executable",
        )
    })?;
    require(
        metadata.is_file() && !metadata.file_type().is_symlink(),
        "PERMISSION_DENIED",
        "The packaged helper must be a regular executable",
    )?;
    Ok(path)
}

pub fn command() -> Result<Command> {
    let mut command = Command::new(executable()?);
    // The console helper retains normal CLI behavior. Only GUI/on-demand children are hidden.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    // Keep a mutable binding on all targets because Windows sets creation flags.
    #[cfg(not(windows))]
    let _ = &mut command;
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renamed_desktop_still_resolves_fixed_sibling() {
        let directory = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "huda.exe" } else { "huda" };
        let helper = directory.path().join(name);
        std::fs::write(&helper, b"test fixture, not executed").unwrap();
        assert_eq!(
            sibling(&directory.path().join("Renamed GUI.exe")).unwrap(),
            helper
        );
    }
    #[test]
    fn only_a_process_inside_an_app_image_is_started_again_through_it() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let content = root.join(".mount_Huda");
        std::fs::create_dir_all(content.join("usr/bin")).unwrap();
        let image = root.join("Huda.AppImage");
        std::fs::write(&image, b"test fixture, not executed").unwrap();
        let inside = content.join("usr/bin/huda-desktop");
        let find = |current: &Path, content: &Path, image: &Path| {
            app_image_in(current, Some(content.into()), Some(image.into()))
        };
        assert_eq!(find(&inside, &content, &image), Some(image.clone()));
        // Both variables are inherited from another AppImage, or the file is gone.
        assert_eq!(find(&root.join("bin/huda-desktop"), &content, &image), None);
        assert_eq!(find(&inside, &content, &root.join("gone.AppImage")), None);
        assert_eq!(find(&inside, &content, Path::new("Huda.AppImage")), None);
        assert_eq!(app_image_in(&inside, None, Some(image)), None);
    }
    #[test]
    fn missing_helper_does_not_respawn_the_gui() {
        let directory = tempfile::tempdir().unwrap();
        assert!(sibling(&directory.path().join("Huda")).is_err());
    }
}
