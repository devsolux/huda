# Native desktop build and packaging

## Prerequisites and reproducibility

Rust 1.101.0, a native C/C++ compiler, Python 3.13 or later, and one reviewed real Cargo.lock are required. SQLite is bundled. The desktop is egui/eframe 0.38.1 with glow and the clipboard, tray-icon 0.29.0 and auto-launch 0.6.1. The core/headless feature path does not require either desktop integration. Builds never download a model or register login startup.

The repository carries the `Cargo.lock` resolved from scratch by Cargo 1.100.1 for the 2026-12-04 dependency upgrade and updated with `cargo update` on 2026-12-11, 2026-12-22 and 2026-12-25. Every build uses it with `--locked`, and no workflow updates dependencies. Review `cargo tree --locked`, license obligations and advisories before a release (`cargo audit` found no vulnerability on 2026-12-22, and three unmaintained-crate warnings).

The tree is formatted with the pinned toolchain, and Clippy is strict (`-D warnings`) for all targets and features; no tests are weakened to claim success. How the checks run, how a release is made and signed, and what its files are called is in [releases and checks](release.md).

`scripts/package_desktop.py TARGET` packs the finished release build of one target into `dist/TARGET`. `TARGET` is one of `linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `macos-x86_64`, `windows-x64` and `windows-arm64`. It refuses a program of another architecture, a universal program, a missing helper or lock, and an existing output. `scripts/check_package.py TARGET --signing ad-hoc` (`none` on Linux and Windows) then checks the finished files the way the release does.

## Apple Silicon / macOS M4

Use a native arm64 terminal, not Rosetta. Run `./dev.sh --help` for the available commands. This script targets `aarch64-apple-darwin` explicitly, sets minimum macOS 13.0 and never sets `target-cpu=native`, keeping the app usable across supported Apple Silicon rather than tying output to one M4 CPU. It runs the pinned rustup toolchain's own binaries (resolved through `rustup which`) and verifies the rustfmt/clippy components, so a Homebrew `cargo` earlier on `PATH` cannot silently substitute another compiler. On 2026-10-09 `doctor`, `check`, `test`, `build` and packaging ran successfully on a macOS 26 Apple Silicon host.

`./dev.sh dmg` builds both binaries, puts them in Huda.app/Contents/MacOS, includes the approved ICNS and Cargo identity/version, and signs from the inside out: first the helper, as `com.devsolux.huda.helper`, then the app, as `com.devsolux.huda`. From this same finished app it makes the package for SoluxHub, which holds only `Huda.app` and no hidden `._` files, and the disk image. A local build has an ad-hoc signature. It **does not** bypass Gatekeeper or constitute Developer ID/notarization, and local packaging never reads a signing credential.

Each architecture gets its own app. There is no universal binary.

## Intel macOS

On a real Intel Mac with the same toolchain:

```sh
cargo clippy --locked --target x86_64-apple-darwin --all-targets --all-features -- -D warnings
cargo test --locked --target x86_64-apple-darwin --all-features
MACOSX_DEPLOYMENT_TARGET=13.0 cargo build --locked --release --target x86_64-apple-darwin --features desktop,rest --bins
python3 scripts/package_desktop.py macos-x86_64
```

The release uses the runner `macos-26-intel`. Rosetta is rejected as a substitute for a native Intel Mac.

## Windows

Install the MSVC desktop build tools/Windows SDK, native Rust, Python and **Inno Setup 7.1.1** explicitly. Its commercial licensing conditions are the publisher's; verify your applicable license before commercial use. The release downloads it with a pinned SHA-256 and checks its Authenticode publisher before installing it into the disposable runner. Huda itself never performs this installation.

```powershell
cargo clippy --locked --target x86_64-pc-windows-msvc --all-targets --all-features -- -D warnings
cargo test --locked --target x86_64-pc-windows-msvc --all-features
cargo build --locked --release --target x86_64-pc-windows-msvc --features desktop,rest --bins
python scripts/package_desktop.py windows-x64
```

For arm64 use `aarch64-pc-windows-msvc` and `windows-arm64`. The release cross-compiles it on x64, because Azure's signing action does not run on an ARM runner, and installs and starts the result on `windows-11-arm`.

The one file for each architecture is a per-user installer. Both programs carry icon/version/manifest resources. The installer needs no administrator rights, installs to `%LOCALAPPDATA%\Programs\Huda` without asking for a folder (an older version that a person put elsewhere is updated where it is), creates a Huda shortcut with AppUserModelID `com.devsolux.huda` and, once every file is in place, writes `Version` and `Program` into `HKEY_CURRENT_USER\Software\SoluxHub\Apps\com.devsolux.huda` for SoluxHub. With `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER` it shows no window. It does not register startup, start the application, install a service, stop a shared Core forcibly or erase the Huda profile on removal. Its uninstaller removes that registry key and only a matching login entry pointing to that installation; the desktop writes that entry as `"<path>\huda-desktop.exe" --background`, which the uninstaller's quoted-path match recognizes. Quit the app and the Core before replacing in-use executables (**Quit Huda and Core**); no force-close path is added.

The private IPC/DACL implementation is new source and must pass native review and tests before use with real data. Inno packaging does not establish that it is correct. Authenticode signing of **Huda** happens only in the release workflow, when all of Azure's values are set ([signing](release.md#signing)); SmartScreen reputation and real Windows login/Defender/upgrade tests remain release gates.

## Linux

The release builds on Ubuntu 24.04, for x86_64 and aarch64, each on a runner of that architecture. [`packaging/linux/prerequisites.sh`](../packaging/linux/prerequisites.sh) installs the C, pkg-config, X11, Wayland, xkbcommon, OpenGL and AppImage build packages. There is no GTK application loop: tray-icon uses KSNI. Desktop sessions need a StatusNotifier-compatible shell to display a tray and an available unlocked Secret Service for credentials. GNOME without a tray host remains usable through the minimized window; no shell extension is silently installed.

On a Mac, a container of the Mac's own architecture builds and checks the AppImage:

```sh
scripts/linux.sh package
scripts/start_appimage.sh dist/linux-aarch64/Huda-*-linux-aarch64.AppImage
```

On Linux itself:

```sh
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo build --locked --release --target x86_64-unknown-linux-gnu --features desktop,rest --bins
python3 scripts/package_desktop.py linux-x86_64
```

The AppImage needs **glibc 2.39 or newer**, for example Ubuntu 24.04, Debian 13, Fedora 40 or RHEL 10. It contains the static type 2 runtime, so no libfuse2 has to be installed, and every library except glibc and the graphics drivers, together with the keyboard layouts. A library that the system has as well is taken from the system, because its graphics drivers need that newer one in the same program. It contains no update information.

Without an argument it opens the desktop. With arguments it is the command line program: `Huda.AppImage status`, `Huda.AppImage mcp stdio`. It creates no menu entry and does not install or move itself; SoluxHub creates the entry `com.devsolux.huda.desktop`. The window reports the same ID, so it belongs to that entry. A login entry and an AI client's configuration name the path of the AppImage itself.

## What still has to be tested by hand

Build/packaging output is labelled `unqualified` and contains lock/provenance metadata. File hashes detect corruption, not safety, licensing or reproducibility on their own.

On every OS test actual launch, first initialization/secret-store prompt, two simultaneous MCP clients and GUI sharing one writer, read-only queries, login enable/disable/relocation, tray show/close/quit, missing tray host, sleep/resume, cancellation/EOF, backup/WAL crash recovery, upgrade/uninstall data retention and authorized offline/online behavior. Test Windows pipe squatting/different SID/remote rejection, DACL inheritance, long/Unicode paths and cancellation lifetime; test macOS Keychain/LaunchAgent/app translocation and Linux X11/Wayland/Secret Service. Record actual results. On 2026-10-09 only the macOS arm64 launch/relaunch/background-relaunch smoke with an isolated HOME, the helper CLI smoke and ad-hoc packaging were executed; everything else in this list remains open.
