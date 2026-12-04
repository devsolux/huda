# Windows AMD64 native candidate

The runtime now contains private DACL/local named-pipe/SID-verification source; the earlier
blanket unsupported-platform stub is removed. The workflow compiles, tests and packages it on
`windows-2025`; that is build evidence, not native security qualification. Native MSVC tests
are a required workflow gate.

`Huda.iss` builds a per-user, non-administrative installer using Inno Setup 7.1.1. Product
version/identifier/staging paths are supplied by `scripts/package_desktop.py` from Cargo
metadata. The approved icon and asInvoker/DPI/long-path manifest are embedded by build.rs.
An additional portable ZIP keeps both executables together.

No startup registration or launch happens during install. The desktop registers login launch
as `"<install dir>\huda-desktop.exe" --background` (auto-launch 0.6.1 quotes the executable in
the Run value). Uninstall preserves all relation profile data and removes only this
install's own matching HKCU login entry.

The release workflow signs both executables, Setup and its uninstaller with Authenticode only
when its `signing` environment holds a `.pfx` certificate (`docs/desktop-build.md`,
Operating-system signing): `package_desktop.py` defines Inno Setup's sign tool with `/S` and
`Huda.iss` uses it. Otherwise the packages are unsigned. SmartScreen/Defender, Unicode/long
paths and real install/upgrade tests remain unqualified.
