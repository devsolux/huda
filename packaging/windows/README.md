# Windows installer

The runtime contains private DACL/local named-pipe/SID-verification source. The release compiles and
packages both architectures on `windows-2025`, tests x64 there, and installs and starts arm64 on
`windows-11-arm`; that is build evidence, not native security qualification.

`Huda.iss` builds a per-user, non-administrative installer using Inno Setup 7.1.1, the only Windows
file of a release. Product version/identifier/architecture/staging paths are supplied by
`scripts/package_desktop.py` from Cargo metadata. The approved icon and asInvoker/DPI/long-path
manifest are embedded by build.rs. The folder is always `%LOCALAPPDATA%\Programs\Huda`.

For SoluxHub the installer writes `Version` and `Program` into
`HKEY_CURRENT_USER\Software\SoluxHub\Apps\com.devsolux.huda` after all files are in place, and the
uninstaller deletes that key. `scripts/check_installer.py` installs, updates and uninstalls it with
SoluxHub's switches. It changes the user's installation, so it runs only on GitHub's runners.

No startup registration or launch happens during install. The desktop registers login launch
as `"<install dir>\huda-desktop.exe" --background` (auto-launch 0.6.1 quotes the executable in
the Run value). Uninstall preserves all relation profile data and removes only this
install's own matching HKCU login entry.

The release signs both programs, the uninstaller and the installer with Azure Artifact Signing when
all six of its values are set (`docs/release.md`, Signing). `package_desktop.py --step programs` hands
over the programs and the uninstaller that Inno Setup wrote, and after Azure signed them
`--step installer` packs them. Otherwise nothing has an Authenticode signature. SmartScreen/Defender,
Unicode/long paths and real install/upgrade tests remain unqualified.
