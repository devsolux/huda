<p align="center">
  <img src="assets/icons/huda-256.png" alt="Huda application icon" width="128" height="128">
</p>

<h1 align="center">Huda</h1>

<p align="center">
  <strong>A local, relation-first knowledge space.</strong><br>
  Typed n-ary relations with immutable history in one SQLite store.<br>
  Native desktop, CLI, MCP and REST — offline by default.
</p>

<p align="center">
  <a href="https://github.com/devsolux/huda/actions/workflows/release.yml"><img src="https://github.com/devsolux/huda/actions/workflows/release.yml/badge.svg" alt="Release workflow"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT license"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/rust-1.100.1-orange.svg" alt="Rust 1.100.1"></a>
  <a href="https://github.com/devsolux/huda/releases"><img src="https://img.shields.io/github/v/release/devsolux/huda" alt="Latest release"></a>
</p>

<p align="center">
  <img src="docs/ss-dark.png" alt="The Huda desktop in its dark appearance. Relation Space shows a graph of nine entities and eight relations, each relation a node joined to its parties, with a negated, a planned and a stale relation drawn differently, and an inspector beside the canvas." width="900">
  <br>
  <sub>Relation Space as a graph, in the dark appearance, with sample data.</sub>
</p>

---

## Overview

Huda stores knowledge as **typed relations**, not documents. Every relation has typed roles,
qualifiers, polarity, modality, conditions and an optional valid time. Every assertion carries an
authenticated technical origin; supporting evidence is optional. History is immutable.

One per-user **Core** owns one SQLite database with a single writer. The native desktop, the
CLI, the MCP server and the opt-in REST server all go through the same application handlers, so
every interface sees the same data and the same rules.

Huda runs entirely on your machine. It does not scan your files, download models or contact
external services unless you explicitly configure and authorize it.

| | |
|---|---|
| Product | Huda |
| Executables | `huda` (CLI, Core, MCP) and `huda-desktop` (native desktop). These are file names only: the app, its menus, windows, tray and installers all say **Huda** |
| Application identifier | `com.devsolux.huda` |
| Rust package | `huda` |

## Features

- **Relation-first model** — typed, n-ary relations with qualifiers, polarity, modality,
  conditions and optional valid time. See the [relation model](docs/relation-model.md).
- **Immutable history** — withdrawing a source preserves independent assertions; nothing is
  silently overwritten or deleted.
- **One authority** — one Core, one SQLite store and one writer per profile, shared by every
  interface.
- **Goal-aware queries** — Query Core evaluates typed goal coverage and returns bounded, typed
  paths without persisting inferences.
- **Offline by default** — provider access, automatic admission and local models are separate,
  explicit opt-ins.
- **Optional local LLM** — a single adapter for a model you configure yourself; graph operations
  work without one.
- **Model Context Protocol** — a stdio MCP server targeting MCP `2026-07-28`, and OpenAPI `3.1.2`
  contracts generated from the handler types.
- **AI client connections** — one list of AI clients with each one's real state, and connect,
  repair and disconnect that show the change first. See [AI clients](#ai-clients-mcp).
- **Native desktop** — an egui application with a sidebar, light and dark appearances that follow
  the system, keyboard and screen-reader support, a tray menu, opt-in launch at login and
  single-instance activation.
- **Graph view** — relations as a list, a graph or exact JSON. In the graph every relation is a
  node joined to each party by a line named for its role, so relations with more than two parties
  draw truthfully, and negations, plans and proposals differ in shape and word. The same data
  always gets the same picture, and expanding an entity grows the graph without moving what you
  have already seen. See [desktop design](docs/desktop-design.md#graph).
- **Optional code adapter** — Tree-sitter syntax parsing behind the `code-adapter` feature (see
  [NOTICE](NOTICE.md)).

## Project status

Huda is a **source candidate**, not a security-qualified release. Use a disposable profile while
evaluating it.

- The [release workflow](.github/workflows/release.yml) lints, tests, builds and packages all
  four supported targets. Between releases, `make ci` checks the developer's own target.
- Native installation, login registration, tray, secret-store and upgrade testing is incomplete.
  So far, only an isolated desktop launch smoke test on Apple Silicon has been run.
- The Windows named-pipe access controls are implemented but not yet natively qualified.
- No release so far is Developer ID–signed, notarized or Authenticode-signed, so Gatekeeper and
  SmartScreen warn on first launch. The release workflow adds these signatures once its
  `signing` environment holds the credentials
  ([operating-system signing](docs/desktop-build.md#operating-system-signing)).
- Huda contains no updater ([updates](#updates)).
- MCP over HTTP, some API routes and the remote, macOS and Windows Bridge backends are incomplete.
- Huda speaks only MCP `2026-07-28`, and Claude Code 2.1.282 still opens with `initialize`, which
  Huda refuses, so that client cannot use Huda yet. See
  [open decision 9](docs/open-decisions.md#9-mcp-clients-that-open-with-initialize).

What remains open before a qualified release is listed in the [threat model](docs/threat-model.md)
and in [open decisions](docs/open-decisions.md).

## Supported platforms

| Platform | Target | Package |
|---|---|---|
| macOS, Apple Silicon | `aarch64-apple-darwin` | `.dmg` containing `Huda.app`; `macos-arm64.app.tar.gz` for SoluxHub |
| macOS, Intel | `x86_64-apple-darwin` | `.dmg` containing `Huda.app`; `macos-x64.app.tar.gz` for SoluxHub |
| Windows, x64 | `x86_64-pc-windows-msvc` | Per-user setup `.exe` and portable `.zip` |
| Linux, x64 | `x86_64-unknown-linux-gnu` | `.deb` built against the Ubuntu 24.04 baseline |

## Installation

Download the package for your platform from
[GitHub Releases](https://github.com/devsolux/huda/releases), then verify it against the
release's `SHA256SUMS`. On Linux:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

On macOS:

```bash
shasum -a 256 --check --ignore-missing SHA256SUMS
```

On Windows, compare the output of `Get-FileHash -Algorithm SHA256 <file>` in PowerShell with the
matching line in `SHA256SUMS`.

Newer releases also include a [Sigstore](https://docs.sigstore.dev/cosign/) bundle
(`<file>.sigstore.json`) for each asset. Set `TAG` to the release tag and `FILE` to the
downloaded package, then verify it with cosign 3.x:

```bash
cosign verify-blob --bundle "$FILE.sigstore.json" --certificate-identity "https://github.com/devsolux/huda/.github/workflows/release.yml@refs/tags/$TAG" --certificate-oidc-issuer https://token.actions.githubusercontent.com "$FILE"
```

For releases up to `v1.3.0`, the workflow file in that identity is `desktop.yml` instead of
`release.yml`. A valid bundle proves which workflow run built the file. It is not an
operating-system code signature. Releases published before signing was introduced include only `SHA256SUMS`.

On macOS, move `Huda.app` to Applications before enabling launch at login.

### Updates

On the Mac, SoluxHub (the DevSolux launcher) installs Huda and its updates from the
`.app.tar.gz` package after checking its signature. Without it, and on Windows and Linux,
download the new version from the release page and install it over the old one. Huda itself never
looks for a new version.

## Quick start

The packages install `huda` and `huda-desktop` side by side, which both executables require.
The Linux package links both into `/usr/bin`. On macOS the helper is
`Huda.app/Contents/MacOS/huda`, and on Windows it is `%LOCALAPPDATA%\Programs\Huda\huda.exe`;
neither installer adds it to `PATH`.

```bash
huda init         # create an empty offline profile and its credentials
huda status       # start the Core on demand and report its state
huda-desktop      # open the native desktop
huda mcp stdio    # serve MCP over stdio
```

In the desktop, **Explore Relations** shows what the profile holds. Choose **Graph** to see it
as a graph: select a node to inspect it, drag to move it, and double-click an entity, or choose
**Expand**, to add its relations.

The desktop can also initialize a profile with **Initialize profile**. Credentials live only in
an unlocked OS secret store; there is no plaintext fallback.

If the secret store loses a credential (a reset keychain, or a moved profile folder, since
credentials are filed under the profile's path), `huda credentials restore` or the desktop's
**Restore Access** issues new ones where needed and keeps every credential that still works.
`huda credentials rotate <actor>` replaces one that may have leaked. Both work while no Core
serves the profile. See `docs/operations.md`.

Requests start one Core on demand. The Core never scans, downloads or fetches anything on its
own, and it exits after 300 idle seconds. `huda core --idle-seconds 0` keeps it in the
foreground.

```bash
huda call list_relation_types --input examples/empty.json
huda call explore_relations --input examples/empty.json
huda ask "What does Project A depend on in production?"
huda contracts --output openapi.json
```

`huda contracts` never overwrites an existing file. Use `--profile <dir>` with any command to
work with a profile other than the default. See [examples](examples/README.md) for the
sample inputs.

## Configuration

### Profiles

Every system keeps the default profile in the same place, beside the other DevSolux products:

| OS | Default profile directory |
|---|---|
| macOS and Linux | `~/.devsolux/huda` |
| Windows | `%USERPROFILE%\.devsolux\huda` |

Both folders are created private to the user. A profile that an earlier release created at
`~/Library/Application Support/Huda`, `%LOCALAPPDATA%\Huda` or `~/.local/share/huda` keeps being
used where it is, until `~/.devsolux/huda` exists. It is never moved, because its credentials are
filed under its path.

Each profile's credentials are stored as `huda.<profile-fingerprint>` entries in the OS secret
store.

### Local model (optional)

No model is bundled or downloaded. Create a configuration from
[the example](examples/local-model.example.json), which stays invalid until you supply the
model's identity, digest and license, then start the Core with it:

```bash
huda core --idle-seconds 0 --model-config /absolute/path/to/local-model.json
```

The adapter only connects to a loopback endpoint (`127.0.0.1:<port>/v1/chat/completions`) and
rejects model tool calls. Without a model, graph operations stay available, and Huda never
fabricates an answer.

### Providers and REST

Provider access and automatic admission are authorized independently and are off by default.
The REST server is opt-in, listens only on `127.0.0.1`, and requires a build with the `rest`
feature (included in release packages):

```bash
huda core --rest-port 8787
```

See [operations](docs/operations.md) for credentials, backup, recovery and provider consent.

### AI clients (MCP)

Huda lists the AI clients you may have and shows each one's real state, on the desktop's
**MCP Clients** tab and on the command line:

```bash
huda mcp clients list                  # every client's state; changes nothing
huda mcp clients connect cursor        # show the change; writes nothing
huda mcp clients connect cursor --yes  # make it, keeping a backup of the file
huda mcp clients disconnect cursor --yes
```

An entry holds a command and arguments, never a secret: the client starts `huda mcp stdio`, which
reads its credential from the OS secret store. Only Huda's own entry changes; comments, order and
other servers stay as they were, and the original stays beside the file as `<file>.huda-backup`.
Nothing runs on launch, and no MCP tool or REST route reaches this list.

**`configured` means the file holds the right entry, not that the client works.** A row shows use
only after the client has called a tool, and it says so when Huda refused the client's handshake.
Huda speaks only MCP `2026-07-28`, so a client that opens with `initialize` fails, as
[open decision 9](docs/open-decisions.md#9-mcp-clients-that-open-with-initialize) records.

Huda changes a client by itself on macOS only; elsewhere each row gives the entry to paste. The
paths come from vendor documentation, and only Claude Code has been exercised for real. Web apps
such as ChatGPT chat cannot reach a server on your computer, so their rows only say why. Claude
Desktop writes its file back while it runs, so quit it before connecting it. See
[operations](docs/operations.md#ai-clients).

## Desktop integration

- **Tray menu:** Show Huda, Ask Huda, Launch at login and Quit Huda.
- **Launch at login** is off by default and enabled only from the desktop or the tray. It uses a
  per-user Run key on Windows, a LaunchAgent on macOS and XDG autostart on Linux. Installers never
  register startup.
- **Single instance:** one desktop runs per profile. A second launch brings the running window to
  the front, and a second `--background` launch exits silently.
- **Shared Core:** quitting the desktop never stops a Core that is serving another client.

Known limitations:

- Launch at login does not support a custom Linux `XDG_CONFIG_HOME`. Huda reports this instead of
  writing an entry that would not work.
- On Linux shells without a tray host, the desktop stays available as a minimized window.
- A registered login entry does not guarantee that the operating system will run it.

## Architecture

```text
Desktop · CLI · MCP (stdio) · REST (opt-in, loopback)
                       │
          shared application handlers
                       │
           one per-user Core, one writer
                       │
                SQLite authority
```

Manual assertions, JSON imports, approved extraction, provider captures and Bridge captures all
pass through the same publication boundary. Query Core alone evaluates goal coverage. One bounded
acquisition controller acts on its results, and one local LLM adapter handles interpretation,
extraction and answers.

Huda deliberately has no second graph, vector or code index, file watcher, cloud service, agent
layer or destructive recovery path. See [architecture](docs/architecture.md) for the details.

## Building from source

**Requirements:**

- Rust 1.100.1 with `rustfmt` and `clippy`; the version is pinned in
  [`rust-toolchain.toml`](rust-toolchain.toml)
- Python 3.13 or later; [`.python-version`](.python-version) names the one the release uses
- A native C/C++ toolchain for your platform

The committed `Cargo.lock` is used with `--locked` everywhere. SQLite is bundled.

### macOS (Apple Silicon)

[`dev.sh`](dev.sh) wraps the full workflow for native `aarch64-apple-darwin`. It never installs
global tools, runs `sudo`, registers startup, deletes profiles or downloads models. It also
always runs the pinned toolchain, even when another Rust comes first on `PATH`.

```bash
rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy
./dev.sh doctor     # check the host and toolchain
./dev.sh setup      # validate optional .env, fetch locked crates and install Git hooks
./dev.sh check      # workflows, formatting, strict Clippy, source and SQLite checks
./dev.sh test       # default, headless and all-feature tests
./dev.sh build      # desktop and helper binaries
./dev.sh run        # debug desktop
./dev.sh dmg        # release .app, .dmg and SoluxHub package, ad-hoc signed for local testing
./dev.sh all        # check, test, build and package
./dev.sh clean      # remove package and test output, keep target directories
./dev.sh clean-all  # also remove target directories, Tauri schemas and mobile build output
```

Setup uses `cargo fetch --locked` and `make hooks` (which requires `pre-commit`).
If a root `.env` exists, setup validates its single-line `KEY=VALUE` syntax before fetching.
Blank lines, comments, optional `export` and quoted values are supported. The file is read
without loading its values into the shell.

Cleanup is scoped to the checkout. `clean-all` recognizes Tauri output under `gen/`
and `src-tauri/gen/`.

Packages are written to `dist/aarch64-apple-darwin/`, and existing packages are never
overwritten. `check` and `test` run `make lint` and `make test`, the checks the release runs on
every target, with the pinned toolchain.

### Other targets

```bash
make ci      # the lock, a native toolchain, workflows, fmt, Clippy, source checks, the tests
cargo build --locked --release --target x86_64-unknown-linux-gnu --features desktop,rest --bins
python3 scripts/package_desktop.py --target x86_64-unknown-linux-gnu
```

The platform prerequisites are covered in [build and packaging](docs/desktop-build.md):

- Apple Command Line Tools on macOS
- MSVC build tools and Inno Setup 7.1.1 on Windows
- the system libraries on Ubuntu 24.04

### Continuous integration

CI runs on your machine. GitHub Actions runs only the release workflow, and nothing starts on a
push to a branch, a pull request or a schedule.

| Command | What it runs |
|---|---|
| `make ci` | The committed `Cargo.lock`, a native toolchain, `make check` (workflows, formatting, Clippy, the source checks and the tests in three feature sets), no tracked secret file, and a worktree the checks left unchanged |
| `make security` | gitleaks over the whole history, `make audit`, and actionlint and zizmor on the workflow |
| `make audit` | Known vulnerabilities in `Cargo.lock`, from `cargo audit` (RustSec) and `trivy fs` |
| `make hooks` | Installs the git hooks of [`.pre-commit-config.yaml`](.pre-commit-config.yaml), once per clone |

The hooks gate every commit and push:

- **pre-commit**: no secret file staged, gitleaks on the staged changes, `cargo fmt --check`,
  the source checks, and for a workflow change `make check-workflows`, actionlint and zizmor.
- **pre-push**: `make ci` for the pushed commit and `make security`. A tree that `make ci`
  already passed on, as after `make github-push`, is not tested a second time.

The tools are `brew install pre-commit gitleaks trivy actionlint zizmor act` and
`cargo install cargo-audit --locked`. `make audit-schedule` runs `make audit` every day with
launchd and posts a notification when it fails; `make audit-unschedule` removes it. `make act`
runs the release workflow's preflight job in Docker as `linux/amd64`; with Docker Desktop on
macOS its last step, the artifact upload, cannot reach act's artifact server and fails.

[`release.yml`](.github/workflows/release.yml) starts when a tag `v` followed by the
`Cargo.toml` version is pushed on `main`. Each run:

1. Refuses a tag that is not on `main`, does not match the version, or has no section in
   `CHANGELOG.md`.
2. Runs the checks of `make ci` on all four targets, each on its own native runner, and builds
   and packages them.
3. Signs the macOS packages with Developer ID and has them notarized, and signs the Windows
   ones with Authenticode, when the `signing` environment holds those credentials. With the
   certificate alone macOS packages are signed but not notarized. Without it they keep an ad-hoc
   signature, and Windows ones stay unsigned
   ([operating-system signing](docs/desktop-build.md#operating-system-signing)).
4. Signs every package and the combined `SHA256SUMS` keylessly with Sigstore cosign, then
   verifies each signature.
5. Publishes a GitHub release with the packages, checksums, signature bundles and the
   changelog section as notes, after approval in the `release` environment. It never deletes
   or replaces a release or an asset.

Started by hand (`make github-workflow`) it is a dry run: steps 1 to 4, with the packages kept
as workflow artifacts and nothing published. It uses Actions minutes, so start it before a
release, not for each change.

`make github-allow-action` sets the repository to allow only the actions the workflow uses
and to give jobs a read-only token. `make github-signing-env` creates the `signing`
environment, which only `main` and tags `v*` may use, for the signing credentials.
`make github-release-env` creates the `release` environment, which only tags `v*` may use and
where you (or `RELEASE_REVIEWER`) approve each release before it is published. Actions are
pinned to release commits and updated manually. See
[dependency versions](docs/dependency-versions.md) for the pinned versions.

## Documentation

| Document | Contents |
|---|---|
| [Architecture](docs/architecture.md) | Authority, schema choices, source lifecycle and deliberate limits |
| [Relation model](docs/relation-model.md) | Entity and relation identity, roles, qualifiers and canonicalization |
| [Operations](docs/operations.md) | Profiles, credentials, Core lifetime, backup and recovery |
| [API contracts](docs/api-contracts.md) | Handler, REST and MCP operation contracts |
| [Build and packaging](docs/desktop-build.md) | Per-platform build, packaging and signing boundaries |
| [Desktop design](docs/desktop-design.md) | The desktop's design contract, tokens and deliberate gaps |
| [Threat model](docs/threat-model.md) | Protected authority, controls and open security obligations |
| [Evaluations](docs/evaluations.md) | Evaluation contract for native and semantic gates |
| [Dependency versions](docs/dependency-versions.md) | Pinned crates, actions and protocol versions |
| [Open decisions](docs/open-decisions.md) | Confirmed findings that wait for a maintainer decision |

## Security

Please report vulnerabilities privately through
[GitHub private vulnerability reporting](https://github.com/devsolux/huda/security/advisories/new),
not in a public issue. See the [security policy](SECURITY.md) and the
[threat model](docs/threat-model.md).

## Contributing

Read [AGENTS.md](AGENTS.md) for the engineering rules and architecture invariants. Run the checks
listed in the [pull request template](.github/PULL_REQUEST_TEMPLATE.md), and report failed or
skipped checks as such.

## License

Huda is released under the [MIT License](LICENSE), Copyright (c) DevSolux (www.devsolux.com).
The optional code adapter contains MIT-licensed code from another project; [NOTICE](NOTICE.md)
carries its copyright notice and the other attributions.
