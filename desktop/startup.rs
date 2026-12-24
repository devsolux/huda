//! Desktop-only, explicitly requested OS login registration. No Core/provider authority.
use auto_launch::{
    AutoLaunch, AutoLaunchBuilder, LinuxLaunchMode, MacOSLaunchMode, WindowsEnableMode,
};
use huda::error::{Error, Result, require};
use std::path::Path;

/// The executable path to register, unquoted: auto-launch 0.6.1 escapes it for the LaunchAgent
/// plist, quotes it as one XDG `Exec` argument and quotes it in the Windows Run value.
fn executable_argument(path: &Path) -> Result<String> {
    let text = path
        .to_str()
        .ok_or_else(|| Error::invalid("Autostart requires a Unicode executable path"))?;
    require(
        path.is_absolute() && !text.chars().any(char::is_control),
        "INVALID_INPUT",
        "Autostart executable must be an absolute path without control characters",
    )?;
    // Do not create a permanent login entry pointing into a mounted DMG / App Translocation.
    #[cfg(target_os = "macos")]
    require(
        !text.starts_with("/Volumes/") && !text.contains("/AppTranslocation/"),
        "INVALID_INPUT",
        "Move Huda.app to Applications before enabling launch at login",
    )?;
    // auto-launch escapes desktop-entry and field-code characters too, but that escaping is
    // not yet qualified on Linux; such a path is rejected until it is.
    #[cfg(target_os = "linux")]
    require(
        !text.contains(['"', '\\', '$', '`', '%']),
        "INVALID_INPUT",
        "Autostart path contains unsupported desktop-entry escape characters",
    )?;
    #[cfg(windows)]
    let text = {
        // canonicalize produces a verbatim prefix on Windows. The Run key and installer
        // use a normal absolute Win32 path; do not strand the login entry on uninstall.
        let path = text.trim_prefix(r"\\?\");
        require(
            !path.starts_with("UNC\\") && !path.starts_with(r"\\"),
            "INVALID_INPUT",
            "Login launch must point to a local Windows installation",
        )?;
        require(
            !path.contains('"'),
            "INVALID_INPUT",
            "Login launch path cannot contain quotation marks",
        )?;
        path
    };
    Ok(text.to_owned())
}

fn launcher(enabling: bool) -> Result<AutoLaunch> {
    #[cfg(target_os = "linux")]
    {
        // Upstream 0.6 hardcodes ~/.config. Never silently register to the wrong XDG directory.
        if let Some(config) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            let home =
                std::env::var_os("HOME").ok_or_else(|| Error::invalid("HOME is unavailable"))?;
            require(
                Path::new(&config) == Path::new(&home).join(".config"),
                "UNSUPPORTED_PLATFORM",
                "auto-launch 0.6 does not support a custom XDG_CONFIG_HOME; no login entry was changed",
            )?;
        }
    }
    let path = std::env::current_exe()?.canonicalize()?;
    // From an AppImage the running file is gone after it ends; the entry starts the AppImage.
    let path = huda::runtime::helper::app_image(&path).unwrap_or(path);
    #[cfg(windows)]
    let path = {
        let value = path.to_string_lossy();
        std::path::PathBuf::from(value.trim_prefix(r"\\?\"))
    };
    // Only a new/updated entry needs a safe launch path. Status/removal must still work
    // after relocating an app into a path which cannot safely be registered.
    let path = if enabling {
        executable_argument(&path)?
    } else {
        path.to_string_lossy().into_owned()
    };
    AutoLaunchBuilder::new()
        .set_app_name(huda::APP_ID)
        .set_app_path(&path)
        .set_args(&["--background"])
        .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent)
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .set_linux_launch_mode(LinuxLaunchMode::XdgAutostart)
        .build()
        .map_err(|_| {
            Error::new(
                "AUTOSTART_ERROR",
                "Cannot configure this user's login registration",
            )
        })
}

/// None is a read-only status refresh. Some(...) is only supplied after explicit UI input.
pub fn apply(requested: Option<bool>) -> Result<bool> {
    let launcher = launcher(requested == Some(true))?;
    if let Some(enabled) = requested {
        if enabled {
            // Enabling again is also an explicit repair after relocating the installed app.
            launcher
                .enable()
                .map_err(|_| Error::new("AUTOSTART_ERROR", "OS rejected login registration"))?;
        } else {
            launcher.disable().map_err(|_| {
                Error::new(
                    "AUTOSTART_ERROR",
                    "OS rejected removal of login registration",
                )
            })?;
        }
    }
    let actual = launcher.is_enabled().map_err(|_| {
        Error::new(
            "AUTOSTART_ERROR",
            "OS login-registration status is unavailable",
        )
    })?;
    if let Some(expected) = requested {
        require(
            actual == expected,
            "AUTOSTART_ERROR",
            "OS registration did not reach the requested state",
        )?;
    }
    // Registration existence is not a promise that OS/session policy will permit login launch.
    Ok(actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_relative_and_control_paths_without_os_registration() {
        assert!(executable_argument(Path::new("relative/huda")).is_err());
        let bad = if cfg!(windows) {
            "C:\\Huda\nInjected.exe"
        } else {
            "/tmp/Huda\nInjected"
        };
        assert!(executable_argument(Path::new(bad)).is_err());
    }
    #[cfg(windows)]
    #[test]
    fn windows_verbatim_prefix_is_not_written_to_login_registration() {
        assert_eq!(
            executable_argument(Path::new(r"\\?\C:\Users\Test\Huda\huda-desktop.exe")).unwrap(),
            r"C:\Users\Test\Huda\huda-desktop.exe"
        );
        // auto-launch quotes the executable in the Run value; it is passed unquoted.
        assert_eq!(
            executable_argument(Path::new(r"C:\Users\Test Name\Huda\huda-desktop.exe")).unwrap(),
            r"C:\Users\Test Name\Huda\huda-desktop.exe"
        );
        assert!(executable_argument(Path::new(r#"C:\Huda\"quoted".exe"#)).is_err());
        assert!(executable_argument(Path::new(r"\\server\share\huda-desktop.exe")).is_err());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_paths_are_passed_unquoted_and_field_codes_are_rejected() {
        // auto-launch quotes a path with a space as one Exec argument.
        assert_eq!(
            executable_argument(Path::new("/opt/Huda App/huda-desktop")).unwrap(),
            "/opt/Huda App/huda-desktop"
        );
        assert!(executable_argument(Path::new("/opt/Huda%F/huda-desktop")).is_err());
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_xml_characters_are_left_to_the_launch_agent_escaping() {
        let path = "/Applications/A&B <'Huda'>.app/Contents/MacOS/huda-desktop";
        assert_eq!(executable_argument(Path::new(path)).unwrap(), path);
        assert!(executable_argument(Path::new("/Volumes/Huda/Huda.app/Contents/MacOS/x")).is_err());
    }
}
