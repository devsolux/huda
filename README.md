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
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/rust-1.101.0-orange.svg" alt="Rust 1.101.0"></a>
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
- **Model Context Protocol** — a stdio MCP server for MCP `2026-07-28`, which also serves clients
  that open with `initialize` (`2025-11-25`, `2025-06-18` and `2024-11-05`), and OpenAPI `3.1.2`
  contracts generated from the handler types.
- **AI client connections** — one list of AI clients with each one's real state, and connect,
  repair and disconnect that show the change first. See [AI clients](#ai-clients-mcp).
- **Native desktop** — an egui application with a sidebar, light and dark appearances that follow
  the system, keyboard and screen-reader support, a tray menu, opt-in launch at login,
  single-instance activation and an About window with the notes of the installed release.
- **Six languages** — the desktop speaks English, German, Turkish, Spanish, French and Arabic,
  which runs from right to left. It follows your system's preferred languages until you choose one
  in Settings. The command line, MCP and REST stay in English.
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

- The checks run on the developer's Mac, natively and in a Linux container, once before a release.
  The [release workflow](.github/workflows/release.yml) builds, signs and checks the files of all
  six targets ([releases and checks](docs/release.md)).
- Native installation, login registration, tray, secret-store and upgrade testing is incomplete.
  So far, only an isolated desktop launch smoke test on Apple Silicon has been run.
- The Windows named-pipe access controls are implemented but not yet natively qualified.
- Releases are Developer ID–signed, notarized and Authenticode-signed only once the release workflow's
  `signing` environment holds the credentials ([signing](docs/release.md#signing)). Until then
  Gatekeeper and SmartScreen warn on first launch.
- Huda contains no updater ([updates](#updates)).
- MCP over HTTP, some API routes and the remote, macOS and Windows Bridge backends are incomplete.
- Of the AI clients, only Claude Code 2.1.282 has been connected for real, and no tool call from it
  has been recorded yet. A client that knows only MCP `2025-03-26` may leave, because Huda does not
  serve that version.

What remains open before a qualified release is listed in the [threat model](docs/threat-model.md)
and in [open decisions](docs/open-decisions.md).

## Supported platforms

| Platform | File of version 1.2.3 | For |
|---|---|---|
| macOS 13 or newer, Apple Silicon | `Huda-1.2.3-macos-aarch64.dmg` | Download |
| | `Huda-1.2.3-macos-aarch64.app.tar.gz` | SoluxHub |
| macOS 13 or newer, Intel | `Huda-1.2.3-macos-x86_64.dmg` | Download |
| | `Huda-1.2.3-macos-x86_64.app.tar.gz` | SoluxHub |
| Windows, x64 | `Huda-1.2.3-windows-x64.exe` (installer) | Download and SoluxHub |
| Windows, arm64 | `Huda-1.2.3-windows-arm64.exe` (installer) | Download and SoluxHub |
| Linux with glibc 2.39 or newer, x86_64 | `Huda-1.2.3-linux-x86_64.AppImage` | Download and SoluxHub |
| Linux with glibc 2.39 or newer, aarch64 | `Huda-1.2.3-linux-aarch64.AppImage` | Download and SoluxHub |

## Installation

Download the file for your platform from
[GitHub Releases](https://github.com/devsolux/huda/releases/latest):

- **macOS**: open the `.dmg` and move `Huda.app` to Applications before you enable launch at login.
- **Windows**: run the installer. It needs no administrator rights.
- **Linux**: make the AppImage executable and start it. It needs no libfuse2.

The release notes say how each file is signed and, where the system warns about a download, how to
open it for the first time. If you have a Huda from before the version numbers started again at 1.0.0,
[remove it first](docs/release.md#new-start-at-100). Your profile stays.

SoluxHub, the DevSolux launcher, installs and updates Huda on macOS, Linux and Windows. It is not
publicly available yet.

### Checking a download

Every file has a [Sigstore](https://docs.sigstore.dev/cosign/) bundle, `<file>.sigstore.json`. Set
`TAG` to the release tag and `FILE` to the downloaded file, then check it with cosign 3:

```bash
cosign verify-blob --bundle "$FILE.sigstore.json" --certificate-identity "https://github.com/devsolux/huda/.github/workflows/release.yml@refs/tags/$TAG" --certificate-oidc-issuer https://token.actions.githubusercontent.com "$FILE"
```

A valid bundle proves which workflow run built the file. It is not an operating-system signature.
To compare a file with `SHA256SUMS`, use `sha256sum --check --ignore-missing SHA256SUMS` on Linux,
`shasum -a 256 --check --ignore-missing SHA256SUMS` on macOS, and
`Get-FileHash -Algorithm SHA256 <file>` in PowerShell.

### Updates

Download the new version and install it over the old one; on Linux, replace the AppImage. Before that,
choose **Quit Huda and Core** in Settings or in the tray menu, and quit the AI clients that use Huda.
Your profile stays where it is. Huda itself never looks for a new version: only SoluxHub does, and it
checks the signature of each file before it updates Huda.

## Quick start

Every package holds the desktop, `huda-desktop`, and the command line program, `huda`. None is added
to `PATH`. On macOS the command line program is `Huda.app/Contents/MacOS/huda`, and on Windows
`%LOCALAPPDATA%\Programs\Huda\huda.exe`. On Linux the AppImage is both: it opens the desktop
without an argument and is `huda` with one, for example `./Huda.AppImage status`.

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

A profile that an earlier Huda made is refused unchanged until you upgrade it with `huda upgrade`
or the desktop's **Upgrade Profile**. Both keep a backup in the profile's folder first. See
[operations](docs/operations.md#database-recovery-and-backup).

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
Huda speaks MCP `2026-07-28`, and the older `2025-11-25`, `2025-06-18` and `2024-11-05` with a client
that opens with `initialize`. Every version gets the same tools with the same permissions.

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

- Rust 1.101.0 with `rustfmt` and `clippy`; the version is pinned in
  [`rust-toolchain.toml`](rust-toolchain.toml)
- Python 3.13 or later; [`.python-version`](.python-version) names the one the release uses
- A native C/C++ toolchain for your platform

The committed `Cargo.lock` is used with `--locked` everywhere. SQLite is bundled.

### macOS (Apple Silicon)

[`dev.sh`](dev.sh) wraps the full workflow for native `aarch64-apple-darwin`. It never installs
global tools, runs `sudo`, registers startup, deletes profiles or downloads models. It also
always runs the pinned toolchain, even when another Rust comes first on `PATH`.

```bash
rustup toolchain install 1.101.0 --profile minimal --component rustfmt --component clippy
./dev.sh doctor     # check the host and toolchain
./dev.sh setup      # validate optional .env, fetch locked crates and install the pre-commit hook
./dev.sh check      # workflows, formatting, strict Clippy, source and SQLite checks
./dev.sh test       # default, headless and all-feature tests
./dev.sh build      # desktop and helper binaries
./dev.sh run        # debug desktop
./dev.sh dmg        # release .app, .dmg and SoluxHub package, ad-hoc signed for local testing
./dev.sh all        # check, test, build and package
./dev.sh clean      # remove package and test output, keep target directories
./dev.sh clean-all  # also remove target directories, Tauri schemas and mobile build output
```

Setup uses `cargo fetch --locked` and `make hooks` (which names a tool that is missing).
If a root `.env` exists, setup validates its single-line `KEY=VALUE` syntax before fetching.
Blank lines, comments, optional `export` and quoted values are supported. The file is read
without loading its values into the shell.

Cleanup is scoped to the checkout. `clean-all` recognizes Tauri output under `gen/`
and `src-tauri/gen/`.

Packages are written to `dist/macos-aarch64/`, and existing packages are never overwritten. `check`
and `test` run `make lint` and `make test` with the pinned toolchain.

### Linux on a Mac, and the other targets

```bash
scripts/linux.sh check     # Clippy and the tests in a container of the Mac's architecture
scripts/linux.sh package   # the AppImage, in dist/linux-aarch64
```

The commands and prerequisites for Linux, Windows and an Intel Mac are in
[build and packaging](docs/desktop-build.md).

### Checks and releases

While you work, run the formatter, the linter and the tests of what you changed. `make hooks`, once
per clone, installs a pre-commit hook that checks format and secrets in seconds. A push starts
nothing, here or on GitHub.

| Command | What it runs |
|---|---|
| `make ci` | Formatting, linting, all tests and a build, on this Mac and on Linux in a container |
| `make security` | Secrets in the history, vulnerabilities, misconfiguration and the workflow |
| `make audit` | Known advisories, and what is outdated |
| `make release-check` | All of them, once before a release, for the commit that gets the tag |
| `make release-tag` | The tag, only for a commit that passed |

GitHub Actions only builds, signs and publishes a release. [Releases and checks](docs/release.md) has
the tools to install, the steps of a release, signing and the repository's settings.

## Documentation

| Document | Contents |
|---|---|
| [Architecture](docs/architecture.md) | Authority, schema choices, source lifecycle and deliberate limits |
| [Relation model](docs/relation-model.md) | Entity and relation identity, roles, qualifiers and canonicalization |
| [Operations](docs/operations.md) | Profiles, credentials, Core lifetime, backup and recovery |
| [API contracts](docs/api-contracts.md) | Handler, REST and MCP operation contracts |
| [Releases and checks](docs/release.md) | Project profile, local checks, release steps, signing and SoluxHub |
| [Build and packaging](docs/desktop-build.md) | Per-platform build and packaging |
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
