//! Desktop-only, explicitly requested OS login registration. No Core/provider authority.
use auto_launch::{
    AutoLaunch, AutoLaunchBuilder, LinuxLaunchMode, MacOSLaunchMode, WindowsEnableMode,
};
use huda::error::{Error, Result, require};
use std::path::Path;

/// What the system has registered to start at login.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registration {
    Off,
    On,
    /// An entry of this app that starts another path: the app was moved, or another copy of it
    /// made the entry. Registering again repairs it.
    Elsewhere,
}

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

/// An entry is this user's own small text file. Anything larger is none of Huda's.
#[cfg(unix)]
fn entry_text(path: &[&str]) -> std::io::Result<String> {
    use std::io::Read;
    let home = std::env::home_dir().ok_or(std::io::ErrorKind::NotFound)?;
    let path = path.iter().fold(home, |path, part| path.join(part));
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(65_536)
        .read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
/// The program that the registered entry starts, None if the entry names none Huda can read.
/// auto-launch only tells whether an entry exists.
#[cfg(target_os = "macos")]
fn registered_program() -> std::io::Result<Option<String>> {
    let file = format!("{}.plist", huda::APP_ID);
    let text = entry_text(&["Library", "LaunchAgents", &file])?;
    Ok(launch_agent_program(&text))
}
#[cfg(target_os = "linux")]
fn registered_program() -> std::io::Result<Option<String>> {
    let file = format!("{}.desktop", huda::APP_ID);
    let text = entry_text(&[".config", "autostart", &file])?;
    Ok(desktop_entry_program(&text))
}
#[cfg(windows)]
fn registered_program() -> std::io::Result<Option<String>> {
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let key = wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run");
    let name = wide(huda::APP_ID);
    // Huda registers for the current user only; auto-launch also counts an entry for everyone.
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut value = vec![0u16; 32_768];
        let mut bytes = (value.len() * 2) as u32;
        // SAFETY: terminated names, a live buffer of `bytes` bytes and a writable size.
        let status = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                value.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        match status {
            ERROR_SUCCESS => {
                let end = value.iter().position(|unit| *unit == 0);
                let line = String::from_utf16_lossy(&value[..end.unwrap_or(value.len())]);
                return Ok(first_argument(&line));
            }
            ERROR_FILE_NOT_FOUND => {}
            status => return Err(std::io::Error::from_raw_os_error(status as i32)),
        }
    }
    Ok(None)
}
/// The first of a LaunchAgent's `ProgramArguments`, as auto-launch writes the plist.
#[cfg(any(target_os = "macos", test))]
fn launch_agent_program(plist: &str) -> Option<String> {
    let (_, rest) = plist.split_once("<key>ProgramArguments</key>")?;
    let rest = rest.trim_start().strip_prefix("<array>")?.trim_start();
    let (program, _) = rest.strip_prefix("<string>")?.split_once("</string>")?;
    Some(
        program
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}
#[cfg(any(target_os = "linux", test))]
fn desktop_entry_program(entry: &str) -> Option<String> {
    first_argument(entry.lines().find_map(|line| line.strip_prefix("Exec="))?)
}
/// The first argument of a command line. Huda registers no path with a quote or an escape in
/// it, so a line that has one names another program anyway.
#[cfg(any(target_os = "linux", windows, test))]
fn first_argument(line: &str) -> Option<String> {
    let program = match line.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"')?.0,
        None => line.split_whitespace().next()?,
    };
    Some(program.to_owned())
}
fn same_program(registered: &str, current: &str) -> bool {
    if cfg!(windows) {
        registered.eq_ignore_ascii_case(current)
    } else {
        registered == current
    }
}

/// None is a read-only status refresh. Some(...) is only supplied after explicit UI input.
pub fn apply(requested: Option<bool>) -> Result<Registration> {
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
    let unavailable = || {
        Error::new(
            "AUTOSTART_ERROR",
            "OS login-registration status is unavailable",
        )
    };
    let actual = if !launcher.is_enabled().map_err(|_| unavailable())? {
        Registration::Off
    } else if registered_program()
        .map_err(|_| unavailable())?
        .is_some_and(|program| same_program(&program, launcher.get_app_path()))
    {
        Registration::On
    } else {
        Registration::Elsewhere
    };
    if let Some(enabled) = requested {
        let expected = if enabled {
            Registration::On
        } else {
            Registration::Off
        };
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
    #[test]
    fn the_registered_program_is_read_from_what_each_system_keeps() {
        let plist = "<dict>\n  <key>Label</key>\n  <string>com.devsolux.huda</string>\n  \
            <key>ProgramArguments</key>\n  <array><string>/Applications/A&amp;B &lt;1&gt;.app/x\
            </string><string>--background</string></array>\n</dict>";
        let program = launch_agent_program(plist);
        assert_eq!(program.as_deref(), Some("/Applications/A&B <1>.app/x"));
        assert_eq!(launch_agent_program("bplist00"), None);
        let entry = "[Desktop Entry]\nName=x\nExec=\"/opt/Huda App/huda\" --background\n";
        let program = desktop_entry_program(entry);
        assert_eq!(program.as_deref(), Some("/opt/Huda App/huda"));
        let program = desktop_entry_program("[Desktop Entry]\nExec=/opt/huda --background\n");
        assert_eq!(program.as_deref(), Some("/opt/huda"));
        assert_eq!(desktop_entry_program("[Desktop Entry]\nName=x\n"), None);
        let program = first_argument(r#""C:\Huda App\huda-desktop.exe" --background"#);
        assert_eq!(program.as_deref(), Some(r"C:\Huda App\huda-desktop.exe"));
        assert_eq!(first_argument("\"never closed"), None);
        assert_eq!(first_argument(""), None);
    }
    /// Registers for real, in a home folder of its own: the test starts itself again with that
    /// home, because changing this process's environment would reach the other tests. Windows
    /// keeps the entry in the registry of the user, which has no disposable copy.
    #[cfg(unix)]
    #[test]
    fn an_entry_for_another_location_is_not_reported_as_on_and_is_repaired() {
        const HOME: &str = "HUDA_TEST_DISPOSABLE_HOME";
        let Some(home) = std::env::var_os(HOME) else {
            let home = tempfile::tempdir().unwrap();
            let test = "startup::tests::\
                an_entry_for_another_location_is_not_reported_as_on_and_is_repaired";
            let run = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", test])
                .env_remove("XDG_CONFIG_HOME")
                .env("HOME", home.path())
                .env(HOME, home.path())
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&run.stdout);
            assert!(run.status.success() && said.contains("1 passed"), "{said}");
            return;
        };
        let home = std::path::PathBuf::from(home);
        assert_eq!(std::env::home_dir().as_ref(), Some(&home));
        let entry = if cfg!(target_os = "macos") {
            std::fs::create_dir(home.join("Library")).unwrap();
            home.join("Library/LaunchAgents/com.devsolux.huda.plist")
        } else {
            home.join(".config/autostart/com.devsolux.huda.desktop")
        };
        assert_eq!(apply(None).unwrap(), Registration::Off);
        assert_eq!(apply(Some(true)).unwrap(), Registration::On);
        let here = std::env::current_exe().unwrap().canonicalize().unwrap();
        let registered = std::fs::read_to_string(&entry).unwrap();
        let moved = registered.replace(here.to_str().unwrap(), "/opt/before/huda-desktop");
        assert_ne!(registered, moved);
        std::fs::write(&entry, moved).unwrap();
        assert_eq!(apply(None).unwrap(), Registration::Elsewhere);
        assert_eq!(apply(Some(true)).unwrap(), Registration::On);
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), registered);
        assert_eq!(apply(Some(false)).unwrap(), Registration::Off);
        assert!(!entry.exists());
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
