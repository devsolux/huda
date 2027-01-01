# Releases and checks

A release of Huda is complete, signed and published in one step, or it is not published. GitHub
Actions does only that. Every other check runs on the developer's computer, once before a release.

## Project profile

| | |
|---|---|
| Name in every release file | `Huda` |
| Repository, default branch | `devsolux/huda`, `main` |
| Source of the version | `Cargo.toml` |
| Files that repeat it | `Cargo.lock`, `packaging/windows/app.manifest` (as `1.2.3.0`), `assets/models/MANIFEST.json` |
| Apps in this repository | One |
| App ID on every system | `com.devsolux.huda` |
| macOS | `Huda.app`, macOS 13.0 or newer, not a menu bar app, team `BJN7MCFNM8` |
| Windows | Inno Setup 7.1.1, for the current user, `%LOCALAPPDATA%\Programs\Huda`, main program `huda-desktop.exe` |
| Linux | AppImage, glibc 2.39 or newer |
| Programs in the app | `huda-desktop` (the desktop) and `huda` (command line, Core and MCP server) |
| Can keep running in the background | `huda` as the Core, until 5 minutes after its last request; `huda mcp stdio`, while the AI client that started it runs; `huda-desktop`, when it is set to keep running after its window is closed or was started at login |
| Targets | All six, none is missing |
| Additional release files | None |
| Signing secrets | GitHub environment `signing` (`main` and tags `v*`) |
| Registries and servers | None |

## Files of a release

```text
Huda-1.2.3-linux-x86_64.AppImage        SoluxHub and download
Huda-1.2.3-linux-aarch64.AppImage       SoluxHub and download
Huda-1.2.3-macos-aarch64.app.tar.gz     SoluxHub
Huda-1.2.3-macos-aarch64.dmg            download
Huda-1.2.3-macos-x86_64.app.tar.gz      SoluxHub
Huda-1.2.3-macos-x86_64.dmg             download
Huda-1.2.3-windows-x64.exe              SoluxHub and download
Huda-1.2.3-windows-arm64.exe            SoluxHub and download
SHA256SUMS
<file>.sigstore.json                    for each of the nine files above
```

[`scripts/release_files.py`](../scripts/release_files.py) holds this list. The workflow uses it to
refuse a missing, additional or wrongly named file.

The names contain the version, so there is no permanent download link. Link to the
[release page](https://github.com/devsolux/huda/releases/latest) instead.

## Checks

| When | What runs |
|---|---|
| While working | The formatter, the linter and the tests of the changed part |
| Commit | The pre-commit hook, a few seconds |
| Push | Nothing |
| Release | `make release-check`, once, before the tag |

| Command | What it checks |
|---|---|
| `make ci` | Committed lock, pinned toolchain, no tracked secret file, formatting, strict Clippy, shell scripts, the source, SQLite, packaging and release script tests, the Rust tests in three feature sets, Clippy and all tests again on Linux in a container, a release build, and a worktree that the checks left unchanged |
| `make security` | gitleaks over the whole history, trivy (vulnerabilities and misconfiguration), actionlint and zizmor |
| `make audit` | Advisories for `Cargo.lock` from `cargo audit` (RustSec) and trivy. Outdated crates, actions and tools are only reported |
| `make release-check` | The version and the changelog, then the three commands above |

`make hooks`, once per clone, installs the hook of
[`.pre-commit-config.yaml`](../.pre-commit-config.yaml). It checks formatting, syntax and secrets of
what is staged, and for a workflow change actionlint and zizmor. It runs no test, no build and
nothing from the network. Clippy is not part of it, because Clippy has to compile Huda first.

An accepted finding goes into the tool's own ignore file with a reason and a date for the next
review. A real secret is never accepted: revoke it.

### Tools

A missing tool stops the command.

```bash
brew install pre-commit gitleaks trivy actionlint zizmor shellcheck gh jq act
```

```bash
cargo install cargo-audit --locked
```

Docker has to run for `make ci`. The Linux container uses the computer's own architecture and the
package list of the release, [`packaging/linux/prerequisites.sh`](../packaging/linux/prerequisites.sh).
The Rust and Python versions are those of `rust-toolchain.toml` and `.python-version`.

Run the checks while the computer is not busy with other work. The parser gives up on a file after
five seconds of elapsed time, and two of its tests come close to that when other builds take the
processor.

### Checks that need another computer

These cannot run on an Apple Silicon Mac. They run in the release and stop it when they fail:

- Clippy, the Rust tests in three feature sets and the script tests on Windows x64 and on an Intel Mac.
- The start of every finished program on its own architecture: Linux x86_64 and aarch64, macOS on
  both architectures, Windows x64 and Windows arm64.
- The start of both AppImages on Debian, Fedora and AlmaLinux.
- Install, update and uninstall of both Windows installers with SoluxHub's switches.
- Authenticode, notarization and Sigstore.

The Rust tests run on Linux arm64 (`make linux`) but not on Linux x86_64 or Windows arm64. Those two
are only compiled, checked and started.

### Code from other people

Read a pull request first, also what it changes in `scripts/`, `packaging/` and `build.rs`. Then run
it in the container only, never with `make ci` or `./dev.sh`: the source is read-only there, and there
is no home folder, no secret and, once the crates are fetched, no network.

```bash
HUDA_LINUX_VOLUMES=huda-review scripts/linux.sh check
```

### Trying a changed workflow

`make act` runs the job `prepare` in Docker as linux/amd64, without any secret. The other jobs need
macOS, Windows or GitHub's identity token.

## Making a release

1. Set the version in `Cargo.toml` and in the files that repeat it, and move the changelog's
   `## [Unreleased]` entries to a section `## [X.Y.Z] - YYYY-MM-DD` for the version. The build bundles
   exactly this section for the About window. Commit. The message must not contain
   `[skip ci]` or a similar mark, because GitHub would ignore the tag as well.
2. `make release-check`. If it fails, fix the cause, commit and start again.
3. `make release-tag`. It refuses if files are uncommitted, or if the check did not pass for exactly
   this commit. The result of the check is in the Git folder (`release-check`), so it is never
   committed.
4. Push the branch, then this one tag, never `git push --tags`:

   ```bash
   git push origin main
   ```

   ```bash
   git push origin v1.2.3
   ```

5. Approve the `publish` job in the `release` environment when everything before it has passed.

If a run fails because of a service, start only the failed jobs again. If the code has to change, use
the next higher version. A tag is never moved or used again, and a published release is never changed.
The only exception is the [new start at 1.0.0](#new-start-at-100).

### Dry run

`make github-workflow` starts the workflow for `main` by hand. It builds, signs and checks everything
and keeps the files as workflow artifacts for 5 days, but never touches a release. It also saves the
cache that a tag's run reads. It uses GitHub minutes, so start it only when it is needed.

### Withdrawing a version

Mark its release as a prerelease and publish a higher version. SoluxHub never goes back to an older
one.

### New start at 1.0.0

Huda's version numbers start again at 1.0.0. For this, once, the older releases, 1.0.0 to 1.4.0, and
their tags are removed from GitHub, and their numbers are free again. From the new release 1.0.0 on,
the rules above apply without exception.

- Only if the first run for `v1.0.0` fails before anything is published, and the code has to change, may
  this tag be deleted and set again, after the owner's yes.
- SoluxHub never replaces an app with the same or a lower version. On a Mac, an older copy, for example
  1.4.0 or the old 1.0.0, is therefore offered no update. On Linux and Windows SoluxHub does not know
  the old copy and offers Huda as new.
- So people remove the old Huda once and then install 1.0.0. First they quit it and the AI clients that
  use it, and wait five minutes until its Core has ended: a Core and a desktop of different versions
  refuse each other. Then, on a Mac, they move `Huda.app` to the Trash. On Windows they uninstall it, or
  delete the folder of the portable version. On Linux they run `sudo apt remove huda`.
- Their knowledge stays. The profile was always outside the app (`~/.devsolux/huda`, before that
  `~/Library/Application Support/Huda`, `%LOCALAPPDATA%\Huda` or `~/.local/share/huda`), and no
  uninstaller of an old version deletes it. The older versions all have database schema 1. The new
  1.0.0 refuses it unchanged until the person runs `huda upgrade` or chooses **Upgrade Profile**, which
  keeps a backup first ([operations](operations.md)).
- Sigstore's public log cannot be deleted. The files of the old releases that have a bundle, 1.1.0 to
  1.4.0, keep a valid proof for this repository and their old tag. This is accepted.

## What the workflow does

[`release.yml`](../.github/workflows/release.yml) starts only for a pushed tag `v1.2.3` or by hand.

| Job | What it does |
|---|---|
| `prepare` | Stops unless the tag is on `main`, matches every file with the version, is higher than every published release and has a changelog section. Decides how each platform is signed and writes that into the job summary |
| `build` | Builds, signs and packs one target, then checks the finished files against that decision. An app for macOS that is signed more weakly than the published one stops the release |
| `start-linux`, `start-windows-arm64` | Start the finished files where the build job cannot |
| `collect` | Requires exactly the files above and writes `SHA256SUMS` |
| `sign` | Signs every file with Sigstore and checks each bundle. Runs no code of the repository |
| `publish` | Only for a pushed tag and after approval: uploads to a draft, compares names, sizes and SHA-256, and publishes in one step. Runs no code of the repository |

A failed target, check or signature means that nothing is published.

## Signing

`make github-signing-env` creates the environment `signing`, which only `main` and tags `v*` may use.
Set a value with `gh secret set <NAME> --env signing` or `gh variable set <NAME> --env signing`, so
that it never appears in the shell history. No value is needed for a release: the table says what
happens without it.

| Platform | Values set | How it is signed |
|---|---|---|
| macOS | Certificate and Apple ID | Developer ID, notarized, ticket stapled to the app and to the disk image |
| macOS | Certificate and API key | The same |
| macOS | Certificate only | Developer ID, not notarized, with a warning |
| macOS | None | Ad-hoc signature, with a warning |
| Windows | All six Azure values | Authenticode with a timestamp: programs, uninstaller, installer |
| Windows | One of them missing | No Authenticode signature, with a notice that names what is missing |
| Linux | — | Linux has no system signature |
| Every file | Nothing to set | Sigstore, without a stored key |

| Secret | Content |
|---|---|
| `APPLE_CERTIFICATE` | The Developer ID Application certificate with its key, as `.p12` in base64. It must hold exactly one valid identity, of the team `BJN7MCFNM8` |
| `APPLE_CERTIFICATE_PASSWORD` | The password of the `.p12` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | For notarization: the Apple Account, an app-specific password and the team ID |
| `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_PRIVATE_KEY` | Instead of the Apple ID: the key ID, the issuer ID and the content of the `.p8` file |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | The login for Azure Artifact Signing |
| `COSIGN_PRIVATE_KEY`, `COSIGN_PASSWORD` | Only for a fork that cannot sign without a key, as secrets of its repository. SoluxHub does not accept such a signature |

| Variable | Content |
|---|---|
| `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_SIGNING_PROFILE` | The endpoint, the account and the certificate profile of Azure Artifact Signing |

- Only a part of Apple's values stops the release in its first job. A value that is set but does not
  work stops it too. It never falls back to a weaker signature.
- Each value reaches only the step that uses it, after everything has been compiled. The certificate
  goes into a temporary keychain with a random password, which a step that always runs deletes.
- notarytool takes the app-specific password only as an argument or from a prompt. On GitHub's
  runner, which is used for one job only, it is an argument for the time of the upload. The API key
  avoids this, because it is a file.
- A signature never gets weaker from one version to the next. Once a release is notarized, the next
  one has to be notarized too, or SoluxHub refuses it.

### Checking a downloaded file

With cosign 3, for a file of version 1.2.3:

```bash
cosign verify-blob --bundle FILE.sigstore.json --certificate-identity "https://github.com/devsolux/huda/.github/workflows/release.yml@refs/tags/v1.2.3" --certificate-oidc-issuer https://token.actions.githubusercontent.com FILE
```

The bundle proves which workflow run built the file. It is no operating-system signature.

Sigstore's log is public. It shows the names of the repository, the workflow and the tag of every
signature, and would do so for a private repository as well.

## SoluxHub

Only SoluxHub, the DevSolux launcher, installs and updates Huda on macOS, Linux and Windows. It gets
versions and downloads from DevSolux Studio, which reads this repository's releases and redirects each
download to the file on GitHub. Studio stores no file and proves nothing: SoluxHub checks the Sigstore
bundle itself, so a wrong link cannot install another app.

The files can also be downloaded by hand. SoluxHub is not publicly available yet, so texts for people
name this way first.

Huda has no updater, looks for no new version and contains no code that talks to SoluxHub or Studio.
What has to stay as it is:

- The file names, the app ID, the name `Huda.app`, the Windows folder and the repository's name and
  owner. The signature names the repository.
- One Sigstore bundle for each file, made by this workflow for exactly this tag. Move cosign to a new
  major version only after SoluxHub has accepted a package signed with it.
- The installer ends with 0 only after a complete installation. It then has written `Version` and
  `Program` into `HKEY_CURRENT_USER\Software\SoluxHub\Apps\com.devsolux.huda`, which its uninstaller
  deletes.
- SoluxHub waits until nothing of Huda is running and ends no program. **Quit Huda and Core**, in
  Settings and in the tray menu, ends the desktop and the Core. An AI client ends the MCP server that
  it started when it quits.
- Only complete, stable releases are published. A test version is the result of a dry run.

## GitHub settings

Set once per repository by a person with admin rights:

- `make github-allow-action`: only GitHub's own actions and the two that the workflow uses may run,
  with a read-only token.
- `make github-signing-env`: the environment `signing`.
- `make github-release-env`: the environment `release`. Only tags `v*` may use it, and a person
  approves each release.

A periodic audit exists only if you want one: `make audit-schedule` runs `make audit` every day with
launchd on this Mac and shows a notification when it fails. `make audit-unschedule` removes it.
