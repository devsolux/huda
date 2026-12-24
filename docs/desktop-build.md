# Native desktop build and packaging — Huda 1.4.0

## Prerequisites and reproducibility

Rust 1.100.1, a native C/C++ compiler, Python 3.13 or later, and one reviewed real Cargo.lock are required. SQLite is bundled. The desktop is egui/eframe 0.38.1 with glow and the clipboard, tray-icon 0.28.0 and auto-launch 0.6.1. The core/headless feature path does not require either desktop integration. Builds never download a model or register login startup.

The repository carries the `Cargo.lock` resolved from scratch by Cargo 1.100.1 for the 2026-12-04 dependency upgrade and updated with `cargo update` on 2026-12-11 and 2026-12-22; CI uses it with `--locked` and only resolves a candidate when no lock is committed. Review `cargo tree --locked`, license obligations and advisories before release (`cargo audit` found no vulnerability on 2026-12-22, and three unmaintained-crate warnings). Every release job checks out the same commit and builds with `--locked`, so the four targets use the committed lock; no workflow job updates dependencies.

The tree is rustfmt-formatted with the pinned toolchain and `cargo fmt --all -- --check` passes; keep it that way before committing. Clippy is strict (`-D warnings`) and passes for all targets and features on macOS; no tests are weakened to claim success. The release workflow runs formatting, Clippy and the tests on each native target, and a failing check stops the release before anything is packaged or signed. Release runs also fail unless the tag equals `v` plus the `Cargo.toml` version, and uploaded artifact names use that version.

## Apple Silicon / macOS M4

Use a native arm64 terminal, not Rosetta. Run `./dev.sh --help` for the available commands. This script targets `aarch64-apple-darwin` explicitly, sets minimum macOS 13.0 and never sets `target-cpu=native`, keeping the app usable across supported Apple Silicon rather than tying output to one M4 CPU. It runs the pinned rustup toolchain's own binaries (resolved through `rustup which`) and verifies the rustfmt/clippy components, so a Homebrew `cargo` earlier on `PATH` cannot silently substitute another compiler. On 2026-10-09 `doctor`, `check`, `test`, `build` and packaging ran successfully on a macOS 26 Apple Silicon host.

`./dev.sh dmg` builds both binaries, puts them in Huda.app/Contents/MacOS, includes the approved ICNS and Cargo identity/version, ad-hoc signs the binaries and bundle, verifies that signature, creates a DMG and the package for SoluxHub, and verifies the image. These local test signatures **do not** bypass Gatekeeper or constitute Developer ID/notarization. Local packaging never reads a signing credential. Only the release workflow adds Developer ID, the hardened runtime and notarization, each only when its `signing` environment holds the credentials (Operating-system signing, below). Do not distribute a candidate as signed or notarized unless its run's summary says so; native smoke qualification remains a separate gate.

## Intel macOS

On a real Intel Mac with the same toolchain:

```sh
cargo generate-lockfile  # only when no reviewed lock exists
cargo fmt --all -- --check
cargo clippy --locked --target x86_64-apple-darwin --all-targets --all-features -- -D warnings
cargo test --locked --target x86_64-apple-darwin --all-features
MACOSX_DEPLOYMENT_TARGET=13.0 cargo build --locked --release --target x86_64-apple-darwin --features desktop,rest --bins
python3 scripts/package_desktop.py --target x86_64-apple-darwin
```

The CI runner is explicitly `macos-26-intel`; Rosetta is rejected as a substitute for native Intel qualification.

## Windows AMD64

Install the MSVC desktop build tools/Windows SDK, native Rust, Python and **Inno Setup 7.1.1** explicitly. Its commercial licensing conditions are the publisher's; verify your applicable license before commercial use. The workflow checks the immutable installer asset's SHA-256 plus its Authenticode publisher before installing that build tool into the disposable runner. Huda itself never performs this installation.

```powershell
cargo generate-lockfile # only when no reviewed lock exists
cargo fmt --all -- --check
cargo clippy --locked --target x86_64-pc-windows-msvc --all-targets --all-features -- -D warnings
cargo test --locked --target x86_64-pc-windows-msvc --all-features
cargo build --locked --release --target x86_64-pc-windows-msvc --features desktop,rest --bins
$env:HUDA_ISCC = 'C:\Program Files\Inno Setup 7\ISCC.exe'
python scripts/package_desktop.py --target x86_64-pc-windows-msvc
```

Output includes a portable ZIP and per-user installer `.exe` (not MSI). Both executables carry icon/version/manifest resources. The installer uses lowest privileges and `%LOCALAPPDATA%\Programs\Huda`; it creates a Huda shortcut with AppUserModelID `com.devsolux.huda`. It does not register startup, start the application, install a service, stop a shared Core forcibly or erase the Huda profile on removal. Its uninstaller removes only a matching login entry pointing to that installation; the desktop writes that entry as `"<path>\huda-desktop.exe" --background`, which the uninstaller's quoted-path match recognizes. Quit the app/Core intentionally before replacing in-use executables; no force-close path is added.

The private IPC/DACL implementation is new source and must pass native review and tests before use with real data. Inno packaging does not establish that it is correct. Authenticode signing of **Huda** happens only in the release workflow, when its `signing` environment holds a certificate (Operating-system signing, below); SmartScreen reputation and real Windows login/Defender/upgrade tests remain release gates.

## Linux AMD64

Build on the fixed Ubuntu 24.04 baseline. The workflow installs C/pkg-config/X11/Wayland/xkbcommon/OpenGL/SSL build dependencies. There is no GTK application loop: tray-icon uses KSNI. Desktop sessions need a StatusNotifier-compatible shell to display a tray and an available unlocked Secret Service for credentials. GNOME without a tray host remains usable through the minimized window; no shell extension is silently installed.

```sh
cargo generate-lockfile # only when no reviewed lock exists
cargo fmt --all -- --check
cargo clippy --locked --target x86_64-unknown-linux-gnu --all-targets --all-features -- -D warnings
cargo test --locked --target x86_64-unknown-linux-gnu --all-features
cargo build --locked --release --target x86_64-unknown-linux-gnu --features desktop,rest --bins
python3 scripts/package_desktop.py --target x86_64-unknown-linux-gnu
```

The `.deb` places both real binaries in `/usr/lib/huda`, with `/usr/bin` symlinks, a correctly named desktop entry, and hicolor PNGs. No maintainer hook starts Huda, registers login startup or deletes user data. Runtime package dependencies are an explicit Ubuntu 24.04 candidate baseline; verify them against the actual ELF `DT_NEEDED`/loader dependencies and a clean install before release. Other distributions/glibc versions are not claimed supported merely because a `.deb` exists. AppImage is not implemented.

## Signing and acceptance boundaries

Build/packaging output is labelled `unqualified` and contains lock/provenance metadata. File hashes detect corruption, not safety, licensing or reproducibility on their own. Nothing on GitHub runs on a push to a branch, a pull request or a schedule; CI, secret scanning and dependency audits run locally (`make ci`, `make security` and the git hooks; README, Continuous integration). `release.yml` is the only workflow and starts by hand as a dry run or when a tag `v<version>` is pushed on `main`. The release workflow first refuses a tag that is not on `main`, does not match `Cargo.toml` or has no `CHANGELOG.md` section, then runs the checks of `make ci` and the build on each of the four native targets. The build job hands only its two smoke-tested binaries on. Once every check and build passes, the `package` job packages them on a fresh native runner, where no dependency's build script has run, and gives them their operating-system signature when the `signing` environment holds the credentials (next section). Once all four targets are packaged, the `sign` job (the only job with `id-token: write`, and without a code checkout) verifies each target's `SHA256SUMS`, requires it to list exactly the downloaded packages, and signs every package plus one combined `SHA256SUMS` keylessly with Sigstore cosign: the job's GitHub OIDC token is exchanged for a short-lived Fulcio certificate naming this workflow, ref and commit, and each signature is recorded in the public Rekor transparency log. It then verifies every bundle against that identity. A dry run signs too, so `make github-workflow` on `main` exercises the signing path; its certificates name `refs/heads/main`, not a release tag, and it publishes nothing. For a pushed tag, the final `publish` job (the only job with `contents: write`, without a code checkout, and behind the `release` environment, which only tags `v*` may use and where a person approves each release: `make github-release-env`) re-checks the checksums and bundles, uploads the packages, the combined `SHA256SUMS` and one `<file>.sigstore.json` bundle per file to a draft release with the changelog section as notes, and then publishes it. It fails rather than delete or replace an existing release, so remove a draft left by a failed run explicitly before repeating it. Require **every** workflow job and the plan's native/semantic/security gates before release.

Verify a downloaded release asset with cosign 3.x, pinning the identity to the release tag. Set `TAG` to the release tag (for example `v1.4.0`) and `FILE` to the downloaded package:

```bash
cosign verify-blob \
  --bundle "$FILE.sigstore.json" \
  --certificate-identity "https://github.com/devsolux/huda/.github/workflows/release.yml@refs/tags/$TAG" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  "$FILE"
```

For releases up to `v1.3.0` the workflow file in that identity is `desktop.yml`. A valid bundle shows which workflow run produced the file. It is not Developer ID signing, notarization or Authenticode, does not change Gatekeeper/SmartScreen behavior and does not qualify the package. Releases published before signing was added (including `v1.0.0`) carry only `SHA256SUMS`.

On every OS test actual launch, first initialization/secret-store prompt, two simultaneous MCP clients and GUI sharing one writer, read-only queries, login enable/disable/relocation, tray show/close/quit, missing tray host, sleep/resume, cancellation/EOF, backup/WAL crash recovery, upgrade/uninstall data retention and authorized offline/online behavior. Test Windows pipe squatting/different SID/remote rejection, DACL inheritance, long/Unicode paths and cancellation lifetime; test macOS Keychain/LaunchAgent/app translocation and Linux X11/Wayland/Secret Service. Record actual results. On 2026-10-09 only the macOS arm64 launch/relaunch/background-relaunch smoke with an isolated HOME, the helper CLI smoke and ad-hoc packaging were executed; everything else in this list remains open.

## The package for SoluxHub

On the Mac SoluxHub installs Huda and its updates. It uses `Huda-<version>-macos-arm64.app.tar.gz` (`macos-x64` for Intel) from the GitHub release and its Sigstore bundle, and checks the signature before it installs anything. The package is made last, from the finished app with its signature and ticket. It holds only `Huda.app` and no hidden `._` files (`COPYFILE_DISABLE=1`). Huda itself contains no updater on any platform: without SoluxHub, download the new version from the release page.

## Operating-system signing

The release's `package` job gives the packages an operating-system signature only when the `signing` environment holds the credentials. Only its macOS and Windows packaging steps read them, on a runner where no dependency's build script has run, and pass them to `scripts/package_desktop.py --sign-from-env`. Each platform falls back on its own:

| Platform | Credentials set | Credentials empty |
|---|---|---|
| macOS | 1. Apple ID and certificate: Developer ID signature with the hardened runtime and a secure timestamp on both binaries and the bundle; the app notarized by Apple and stapled, then the DMG made from it signed, notarized and stapled too. 2. Certificate only: the same signatures, not notarized | 3. No certificate: ad-hoc signature, not notarized |
| Windows | Authenticode (SHA-256, RFC 3161 timestamp) on both executables, Setup and its uninstaller | Unsigned |
| Linux | None | None |

Either way the `sign` job then signs every package and `SHA256SUMS` with Sigstore cosign, so every release can be verified the same way. Credentials that are only partly set fail the run instead of falling back, Apple's already in the `preflight` job, which sees only which of them are set. An Apple ID without the certificate only gives a warning, because Apple notarizes only apps signed with a Developer ID. A certificate that cannot be used fails the run. Each package's `build-info.json` records `signed_release` and `notarized`, and the job summary names each target's signature. Locally, `package_desktop.py` reads no credential unless `--sign-from-env` is given.

`make github-signing-env` creates the `signing` environment and allows only `main` and tags `v*` to deploy to it, so a run from another branch or tag gets none of its secrets. Set each secret with `gh secret set <NAME> --env signing`:

| Secret | Content |
|---|---|
| `APPLE_CERTIFICATE` | Base64 of the Developer ID Application certificate and its private key, exported as `.p12` |
| `APPLE_CERTIFICATE_PASSWORD` | The `.p12` password |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarization with an Apple Account: its email, an app-specific password and the team ID |
| `WINDOWS_CERTIFICATE` | Base64 of the Authenticode code-signing certificate and its private key, exported as `.pfx` |
| `WINDOWS_CERTIFICATE_PASSWORD` | The `.pfx` password |

The `.p12` must hold exactly one Developer ID Application identity, of the team `BJN7MCFNM8`. For example:

```bash
base64 -i DeveloperIDApplication.p12 | gh secret set APPLE_CERTIFICATE --env signing
gh secret set APPLE_CERTIFICATE_PASSWORD --env signing
gh secret set APPLE_ID --env signing
gh secret set APPLE_PASSWORD --env signing
gh secret set APPLE_TEAM_ID --env signing
```

On macOS the certificate lives in a temporary keychain for the run, which is deleted afterwards; `xcrun notarytool submit --wait` notarizes the app and then the DMG, `xcrun stapler` staples each ticket, and `spctl` must accept the app before anything is made from it. On Windows the `.pfx` is imported into the runner user's certificate store, so no password is on a command line; `signtool` from the newest installed Windows SDK signs by thumbprint, Inno Setup signs Setup and its uninstaller with the same command, and the imported certificates are removed afterwards. A failing command never prints a credential.

Limits:

- Most publicly trusted Authenticode certificates issued since June 2023 keep their key in a hardware module and cannot be exported as `.pfx`. Such a certificate needs its provider's signing service (Azure Artifact Signing, for example), which this path does not cover.
- The hardened runtime is on without entitlements; Huda loads no third-party code at run time. No Developer ID or Authenticode build has run yet, so check Keychain access, login launch and the tray on the first signed release.
- A signature or notarization does not qualify a package.
