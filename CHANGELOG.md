# Changelog

## Unreleased

### Added

- **The desktop speaks six languages:** English, German, Turkish, Spanish (Spain), French and Arabic,
  with a complete right-to-left layout. It follows the first of the system's preferred languages that
  it has, also when that changes, and otherwise uses English. **Settings › Language** chooses another
  one at once, without losing the current screen or anything entered, and **Automatic** goes back to
  the system. The choice is kept in the profile. The command line, MCP, REST and log output stay in
  English, and names, identifiers and JSON are never translated. New dependencies of the desktop:
  sys-locale 0.3.2, ICU4X 2.4.0 and unicode-bidi 0.3.18. The Linux desktop now carries the font Noto
  Sans Arabic. See `docs/desktop-design.md`, Languages.
- Releases for Linux on aarch64 and Windows on arm64.
- SoluxHub, the DevSolux launcher, installs and updates Huda on macOS, Linux and Windows. The macOS
  app is packed for it as `Huda-<version>-macos-<aarch64|x86_64>.app.tar.gz`, and the Windows
  installer records its version and program for it in the registry. Huda itself contains no updater:
  without SoluxHub, download the new version from the release page.
- **Quit Huda and Core**, in Settings and in the tray menu, also ends the Core, so that nothing of
  Huda keeps running, for example before an update.
- `docs/release.md` describes the checks, the steps of a release and its signing.

### Changed

- **The desktop has a new look and layout**, after Apple's Human Interface Guidelines.
  - Each area has a header that stays in place, with its title at the leading edge and its actions at
    the trailing one. The content scrolls as one page, also in Settings, and follows the keyboard.
  - List, Graph and JSON are one segmented control. Buttons are capsules that show a press, and a slow
    press now counts: before, holding a button for more than 0.8 seconds did nothing.
  - The sidebar has blue icons and collapses with its button or Control-Command-S.
  - Ask Huda is one field with its options and its button in it, and Command-Return asks.
  - Editor, Sources and Integrations no longer share one input. Sources and Integrations offer only
    their own operations, and each says whether an operation only reads or can change something.
  - An empty area says what will appear in it, and a new profile starts with its setup in the middle of
    Relation Space.
  - The macOS menu bar has the menus View, with the eight areas, and Window.
- The version in the source is 1.0.0 again. The published releases 1.0.0 to 1.4.0 stay as they are, and
  `make release-check` refuses a version that is not higher than them.
- **Linux: an AppImage replaces the `.deb`.** It runs on every system with glibc 2.39 or newer and
  needs no installation. Without an argument it opens the desktop, and with one it is the `huda`
  command, for example `Huda.AppImage mcp stdio`. Remove the old package with
  `sudo apt remove huda`; your profile stays. Then connect your AI clients again and turn on launch
  at login again, because both named the removed files.
- **Windows: the installer is the only file.** The portable `.zip` is gone. The installer no
  longer asks for a folder.
- Release files have new names, `Huda-<version>-<system>-<architecture>`, for example
  `Huda-1.2.3-macos-aarch64.dmg` and `Huda-1.2.3-windows-x64.exe`.
- The release workflow builds, signs, checks and publishes six targets. It compares the finished
  files with a signing plan, starts each program on its own architecture, opens the AppImages on
  Debian, Fedora and AlmaLinux, and installs, updates and uninstalls the Windows installers. A
  release whose macOS signature would be weaker than the published one is refused.
- macOS signing has three cases: with an Apple ID or an API key (Developer ID, notarized), with the
  certificate only (Developer ID, not notarized), and without one (ad-hoc). The certificate must
  belong to the team `BJN7MCFNM8`. Half a set stops the run in its first job. The app now has its own
  notarization ticket, not only the DMG. The secret `APPLE_APP_SPECIFIC_PASSWORD` is now
  `APPLE_PASSWORD`; `APPLE_SIGNING_IDENTITY` is gone.
- Windows signing uses Azure Artifact Signing instead of a `.pfx` file. `WINDOWS_CERTIFICATE` and
  `WINDOWS_CERTIFICATE_PASSWORD` are no longer used.
- The full checks run once before a release, not for a commit or a push. `make release-check` runs
  them, and `make release-tag` makes the tag only for the commit they passed on. The pre-push hook is
  gone, and the pre-commit hook takes seconds; run `make hooks` once to switch. `make ci` now also
  runs Clippy and the tests on Linux, in a container, and builds the release programs. `make audit`
  also reports outdated crates, actions and tools.
- Claude Code now loads the shared rules: `CLAUDE.md` imports `AGENTS.md` with `@AGENTS.md`
  instead of only linking to it, and keeps just what is specific to Claude Code. The dependency
  and runtime standards skill reaches Claude Code through a relative symlink in `.claude/skills/`,
  while Codex reads it from `.agents/skills/`, so both use one copy. `AGENTS.md` no longer
  repeats that skill's rules, and holds the rules for checks and releases.
- The copyright notice is `Copyright (c) DevSolux (www.devsolux.com)`, without a year, in
  `LICENSE`, both About panels, the macOS bundle and the Windows file details. The license is
  still MIT.
- Dependencies are at their current releases: egui 0.38.1, tray-icon 0.29.0, toml_edit 0.25.22,
  tree-sitter 0.27.3, the C# grammar 0.25.1, the PHP grammar 0.26.0 and the compatible updates under
  them, among them rustls 0.23.49 and aws-lc-rs 1.20.0. The release workflow installs cosign v3.1.7.
  See `docs/dependency-versions.md`, 2026-12-22 update and 2026-12-25 dependency update.
- The optional code adapter reads more PHP and C# without an error, for example a trailing comma in a
  PHP group `use` and a C# call that passes a variable named `async`.
- Huda is built with Rust 1.101.0. Building it from source needs Rust 1.101 or newer. See
  `docs/dependency-versions.md`, 2026-12-25 Rust 1.101.0.
- The optional code adapter publishes a C# union as a struct with its members, and reads C# whose
  `#if` branches share one body, which it refused before.
- `list_proposals` shows a refresh of a reviewed assertion only while a review can decide it, to
  the owner of the assertion, before other proposals and with the assertion's version and status.

### Fixed

- Manual review: an approved fact no longer stays stale for good after its source's next import.
  `review_assertion` takes the `proposal_id` of the listed refresh, and approving it moves the
  fact to the new revision; a rejected statement can be approved the same way. A refresh stored
  by an earlier version does not name its revision and is not listed: import the source again.
- A question that names a time ("in 2019") without `valid_at` is still answered without it, but
  `unknowns` says so, and the status is no longer `answered`. The time was dropped silently.
- `NOTICE.md` names code-graph-mcp as the source of the optional code adapter's parser and
  carries its MIT copyright notice and terms, which were missing. Every package ships the file.
- Knowledge expansion:
  - Provider facts become fresh again after their retention ends. A capture fetched again with
    unchanged content was treated as a repeat of the first, so its relations stayed stale until
    the item was edited or a policy changed.
  - The 16 Wikidata properties read per item are ones Huda can map, in number order. They were
    the first 16 of all properties as text, so an item with many identifiers gave no relation.
  - Older Wikidata statements, whose IDs spell the item in lowercase, are mapped.
  - A seed that already is a local entity no longer starts a Wikidata read. The import could not
    meet its goal, and left the name ambiguous for later questions.
  - A Wikipedia page rendered again without an edit is a new capture instead of a failed job.
  - A provider timeout ends the job as `partial` with its report, as documented. Most failed it.
- Relations: a rejected statement no longer keeps statements that its source removed active;
  periods that cannot overlap are no conflict when one of their other bounds is unknown; and one
  type spelled `@1` and `@01` at one anchor is refused as a duplicate, not a storage error.
- Without a model, a question names every entity in it: "Does Django depend on Go?" lost "Go",
  because "Django" contains it, and could report the goal as met.
- `huda mcp stdio` answers a blank, non-UTF-8 or oversized line, a batch and a bare value with an
  error and goes on. The first three ended the server and every request in flight, and the last
  two got no answer.
- AI clients:
  - When Claude Code's own command fails to add the new entry, the old one is put back, or the
    error says that it is gone. An entry without a command, or a disabled one, is replaced.
  - The backup of a client's file is whole or absent, and a file that the client saves during a
    change is left alone.
  - Disconnecting Codex keeps the comments above Huda's table.
  - The `claude mcp add` command to paste is quoted for the shell.
- Desktop: authorizing a write covers only the operation and JSON it was given for. The box stayed
  ticked when either changed.
- Core and REST: a failed `accept` no longer ends the listener at once, a REST request refused
  before its body was read still gets its answer, a REST path segment with `&` or `+` is not cut,
  and on Windows cancelling a request while it is written no longer spins forever.
- The Linux Bridge starts for a user who already runs more than 64 threads.
- `make github-pull` fails when it cannot read origin instead of reporting nothing to pull.

## 1.4.0 — 2026-12-11

### Added

- Operating-system signing in the release workflow, from the credentials in a new `signing`
  environment: Developer ID with the hardened runtime, notarization and a stapled ticket for
  the macOS packages, and Authenticode for the Windows executables, Setup and its uninstaller.
  A platform whose credentials are empty falls back to an ad-hoc signature (macOS) or none
  (Windows), and Sigstore cosign still signs every package either way; credentials that are
  only partly set fail the run. `build-info.json` records whether a package is signed and
  notarized, and the run's summary names each target's signature. `make github-signing-env`
  creates the environment, which only `main` and tags `v*` may use. See
  `docs/desktop-build.md`, Operating-system signing.

### Changed

- The `desktop.yml` workflow is replaced by `release.yml`, the only workflow. A release is now
  made by pushing a tag `v<version>` on `main`: the workflow lints and tests the four targets,
  builds, packages and signs them, and publishes the GitHub release with this file's section as
  notes. Started by hand it is a dry run that publishes nothing. Sigstore identities of later
  releases name `release.yml`.
- The release packages in a new `package` job on a fresh runner: the build job hands it only
  its two smoke-tested binaries (`package_desktop.py --collect-binaries`, then `--binaries`), so
  no dependency's build script runs where signing credentials are. `make check-workflows`
  allows a workflow no stored secret but those credentials, each by name.
- `make github-release-env` creates the `release` environment of the publish job: only tags
  `v*` may use it, and a named reviewer approves each release. Before, nothing created it, so
  the first tagged run would have created it without a rule and published unapproved.
- CI runs locally, so nothing on GitHub starts on a branch push, a pull request or a schedule.
  `make ci` runs `make check` (the checks the release runs on each target) together with the
  lock, native-toolchain, secret-file and unchanged-worktree checks. `make security` runs
  gitleaks over the history, `make audit` (`cargo audit` and trivy) and actionlint and zizmor.
  `make hooks` installs pre-commit hooks that check formatting, the source and gitleaks on each
  commit, and `make ci` and `make security` before each push. `make audit-schedule` runs
  `make audit` daily with launchd.
- `./dev.sh check` and `./dev.sh test` run `make lint` and `make test` with the pinned toolchain.
  `make github-push` runs `make ci` and `make security` before it commits, needs a
  `<type>: <what changed>` message and scans staged changes with gitleaks. `make github-workflow`
  starts a release dry run and `make github-allow-action` sets the repository's Actions
  permissions.
- Huda is built with edition 2024 and declares `rust-version = "1.100"`. The code uses let
  chains, rustfmt's 2024 style, `str::trim_prefix`/`trim_suffix`, `core::mem::DropGuard` and
  `Vec::from_fn`. Cargo's `unused_dependencies` lint is on.
- The developer scripts need Python 3.13 or later. `.python-version` names 3.15.3, the release's
  Python, and `make` and `./dev.sh` use it when it is installed.
- `make ci` refuses a `rustc` other than the one `rust-toolchain.toml` pins, and a Python older
  than 3.13.
- Packaging and the smoke test find the binaries through `cargo metadata`, so
  `CARGO_TARGET_DIR` and `build.target-dir` work.
- `make act` removes its container after a failed run.
- `.agents/skills/dependency-and-runtime-standards` records the toolchain, version and upgrade
  rules, and `AGENTS.md` points to it.
- Login launch: auto-launch 0.6.1 escapes and quotes the executable path itself, so Huda passes
  it unquoted. On macOS, Huda.app can now be registered from a folder whose path contains `&`,
  `<`, `>`, `"` or `'`. The Windows Run value is unchanged.

### Security

- The bundled SQLite moves from 3.53.2 to 3.54.1 (rusqlite 0.42.0, libsqlite3-sys 0.40.0) for
  RUSTSEC-2026-0459 (CVE-2026-119375): before 3.54.0, a database opened with a `-wal` file of a
  different page size could return uninitialized memory to queries.
- url 2.5.9 (with form_urlencoded 1.2.3), under reqwest, for RUSTSEC-2026-0592
  (GHSA-hrj5-67jp-wqp9): `Url::origin()` overflowed the stack on nested `blob:` URLs. Neither
  Huda nor reqwest calls it. A `^` in a URL path is now sent percent-encoded, as the URL
  Standard asks.

### Dependencies

- Compatible updates of 78 locked packages, and toml_edit 0.25.19. tokio 1.54.1 and rustix 1.1.6
  clear the unsound warnings RUSTSEC-2026-0386 and -0486, and the two yanked packages are
  replaced. webpki-root-certs 1.0.12 drops seven roots Mozilla no longer trusts for TLS.
  `cargo audit` reports no vulnerabilities and three unmaintained-crate warnings.
- eframe/egui 0.38.0. Copy and paste keep working: eframe made the clipboard an optional
  feature, and the desktop now asks for it. A sheet is still one modal dialog for a screen
  reader; since 0.37, egui would wrap it in a second, unnamed one. On Linux, copy and paste
  under Wayland can also go through the data-control protocol. egui 0.38 pads and rounds inline
  code and centres the text of single-line fields.
- Rust 1.100.1 is the pinned toolchain (was 1.99.0). It includes the 1.99.1 fix for a
  miscompilation of FFI `bool` return values on x86-64.
- tray-icon 0.28.0, auto-launch 0.6.1, windows-sys 0.101.0 and the C# grammar 0.24.0, which
  parses C# 14 extension declarations and file-based app directives.
- Cargo.lock is resolved afresh (570 entries), with compatible updates that include blake3 1.8.9,
  sha2 0.11.3, clap 4.6.10, jsonc-parser 0.34.2, toml_edit 0.25.21, rustls 0.23.48 and
  hyper 1.13.0. pin-project-lite 0.2.19 replaces the yanked 0.2.17.
- CI and release tools: actions/setup-python v7.1.0, sigstore/cosign-installer
  v4.1.4 with cosign v3.1.6, and Inno Setup 7.1.1, which fixes how 64-bit installers announce
  checked list items to screen readers. cosign 3.1.6 fixes four advisories
  (GHSA-2x42-5f92-cm4x, GHSA-vv3j-mww7-7h5p, GHSA-m887-h3mp-ww97, GHSA-8984-84r5-8mvx) in
  container and attestation verification and in its local OCI layout; the release's
  `sign-blob` and `verify-blob` with bundles were not affected.
- rusqlite 0.44.0 bundles SQLite 3.55.0 (libsqlite3-sys 0.41.0). SQLite 3.55.0 adds a limit on
  common table expressions, and `PRAGMA integrity_check` and `quick_check` detect more kinds of
  damage; Huda's code needed no change. serde 1.0.230 replaces the yanked 1.0.229, which had
  stopped `cargo update` from resolving. serde_json moves to 1.0.157, and getrandom 0.4.4 uses
  `CCRandomGenerateBytes` on macOS. 34 other locked packages take compatible updates, among
  them hyper 1.13.1, muda 0.22.2 and accesskit_unix 0.24.2. CI and the release use Python
  3.15.3.

## 1.3.0 — 2026-11-08

### Added

- AI client connections: `huda mcp clients list|connect|disconnect` and the desktop's MCP Clients
  tab list 20 clients with each one's real state, and connect, repair and disconnect them. A change
  is shown first and needs `--yes` or the tab's agreement, touches only Huda's entry, keeps a
  backup and is read back. An entry holds no secret, and no MCP tool or REST route reaches this.
- `huda mcp stdio --client <id>` records, in a private profile file, when that client last called
  a tool and when Huda last refused its handshake, so a row can say why a configured client fails.
- A redesigned desktop, following the macOS guidelines: a sidebar instead of tabs, the system font
  at the macOS type scale, light and dark appearances that follow the system, grouped sections,
  sheets for changes, and a Settings area for what was on every screen. Relations are drawn with
  the crossbar of the icon, and exact JSON stays one click away. See `docs/desktop-design.md`.
- Screen-reader and keyboard support on the desktop: every control is named, rows are read as
  they are seen, areas have headings, sheets are modal dialogs that open with focus on Cancel,
  results announce themselves, and a ring shows keyboard focus. Tests read the real accessibility
  tree. It has not yet been heard with a real screen reader.
- A **Graph** view of relations in the desktop, beside the list and the JSON. Each relation is a
  node joined to every party by a line named for its role, so relations with more than two parties
  draw truthfully. Negations, plans, proposals and stale relations differ in shape and word. The
  same graph always gets the same picture; double-click or **Expand** adds an entity's relations
  at the snapshot shown, and only the new part moves. Nodes are named controls for keyboard and
  screen readers. No new dependency: it is drawn with egui's own canvas.
- `huda credentials restore` and the desktop's **Restore Access** give an initialized profile
  working credentials again after the OS secret store lost one (a reset keychain, a moved profile
  folder) or one stopped matching. Every credential is read first, so a locked store changes
  nothing, and credentials that still work are kept. `huda credentials rotate <actor>` replaces
  one that may have leaked. Both run under the Core lease like `huda init`, never as a Core
  operation; they keep scopes and permissions, never re-enable a revoked principal, and are
  audited.

### Known limitations

- The desktop's menu bar has only Huda's application menu, and there is no vibrancy. See
  `docs/desktop-design.md`.
- Huda speaks only MCP `2026-07-28`, so a client that opens with `initialize` cannot use it. Claude
  Code 2.1.282 does. See open decision 9.

### Changed

- New application icon: a flat H whose amber crossbar is the relation between two entities. Icons
  from 128px up follow the macOS grid with a transparent surround, and icons up to 64px fill the
  canvas so that the mark stays legible in the tray, title bar and taskbar.
- The default profile is `~/.devsolux/huda` on every system (`%USERPROFILE%\.devsolux\huda` on
  Windows), beside the other DevSolux products, instead of a different folder per system. A
  profile an earlier release created keeps being used where it is, because its credentials are
  filed under its path; nothing is moved.
- `./dev.sh run` starts the debug desktop from a development `Huda.app`, so macOS shows it as
  Huda with `com.devsolux.huda` instead of `huda-desktop` with no identifier.
- Every name a person sees is Huda. The macOS menu bar has Huda's own application menu (About
  Huda, Settings…, Hide Huda, Quit Huda) instead of one named after the `huda-desktop` file; the
  tray tooltip and the Windows file description say Huda. Settings has an About section with a
  short description, version, identifier, license and copyright, which the macOS About panel and
  `--help` share through `description` in `Cargo.toml`.
- A client reads its credential from the OS secret store once and keeps it in memory, instead of
  on every request, so the desktop and MCP servers no longer risk a system prompt per request.
  When the Core refuses a remembered credential, the client reads it again and retries once, so a
  restore or rotation needs no restart.
- When the Core cannot save a new principal's credential, the error is `SECRET_STORE_UNAVAILABLE`
  (HTTP 503) instead of `AUTH_REQUIRED` (401), which told an authenticated admin to sign in again.
  Reading a credential still fails as `AUTH_REQUIRED`.

### Fixes

- A lost credential is no longer a dead end. The desktop offered Initialize Profile, which an
  initialized profile refuses; it now offers Restore Access, and a locked secret store shows its
  own reason instead of either. A missing credential, and one the profile no longer accepts, name
  `huda credentials restore`, and a session with no secret store names the stores Huda can use.
- Unit tests use an in-memory stand-in for the OS secret store, so no test can read or change the
  keychain of the person running it.
- A profile that was never set up no longer reports "Unlock the OS secret store". A missing
  credential, a locked or refusing secret store and a store failure now each say what to do, under
  the same `AUTH_REQUIRED` code.
- The desktop sends no request before setup, offers Initialize Profile in every area that talks to
  the Core, and shows the helper's own reason when setup fails instead of sending you to a
  terminal.
- The Core's socket appears only once it is private to its owner. A client that started a Core
  could find it a moment earlier, refuse it as unsafe and fail with "Unsafe IPC socket".
- On macOS a request no longer fails now and then with `IO_ERROR` after the Core has answered.
  macOS refuses a socket timeout once the Core has closed the connection, and a client that read
  the answer in more than one piece took that refusal for a failure.

### Security

- Dependency update for three advisories: rustls-webpki 0.103.16 (RUSTSEC-2026-0382) and
  webpki-root-certs 1.0.11 (RUSTSEC-2026-0383) stop trusting distrusted emSign certificates, and
  ctutils 0.4.8 (RUSTSEC-2026-0385) hardens its constant-time masks.

## 1.2.0 — 2026-10-16

### Changed

- A goal context that, together with its relation markers, exceeds 512 KiB is trimmed instead of
  refused with `LIMIT_EXCEEDED`. Relations outside every slot basis go first; path steps,
  conflict sides and one basis per slot stay. The context is marked `truncated`, and
  `goal_met` is false.
- Expansion ends as a `partial` job with stop reason `exhausted`, `rate_limited` or
  `provider_timeout`, keeping its report, when its budget runs out, a provider asks for
  backoff or a provider response times out. Previously the job failed.
- `huda init` and `add_principal` replace a secret-store entry left at the same profile path
  instead of adopting it. A refused request still writes nothing.
- A provider backoff (`Retry-After`, 503, `maxlag`) is kept in the private profile file
  `provider-backoff`, so it outlasts an idle-retired Core.
- Lifting the profile-wide offline switch requires `admin`. A policy holder can no longer
  replace provider consent that belongs to a scope it cannot write.
- Typed output of a Bridge process may not attach evidence, and what it asserts is recorded as
  `extracted`.

### Security

- A source keeps the capture origin of its history. A provider-created source accepts only that
  provider's captures, so an `ingest` principal can no longer publish forged provider facts,
  or withdraw real ones, under the provider-created policy.
- A reviewer's rejection is durable. A refresh of the same statement goes back to review
  instead of reopening it, even under auto-admission.
- Semantic extraction (ingest, Bridge text and Wikipedia expansion) shows the model only the
  entities and labels of the scope its output is published to, not the caller's other scopes.
- `configure_bridge` checks the scope before it examines any path, so its errors are no
  file-existence oracle. Paths under `/proc`, `/sys` and `/dev` are refused.

### Fixes

- Query Core: seeds that resolve to one entity no longer cover a typed connection through an
  empty path, and the negated twin of a mid-path step is checked for conflicts.
- A committed `assert_relation` request is replayed from its record after the policy epoch
  moved on; a revoked caller still gets no replay. A retried source import is identified by
  its request inputs, not by data a model may extract differently. Records written by earlier
  builds still replay.
- `add_principal` validates its input, epoch and actor before the OS secret store is written,
  and issuance is serialized without holding the store lock across a secret-store prompt.
- Expansion checks its item and page caps before searching and starts a term only when its
  worst case fits the request budget. A repeated expansion of an unchanged cached capture
  replays the earlier publication.
- Source admission compares the registered type key, as review does, so `@01` and `@1` are
  admitted alike. A Wikidata string longer than the 4096-byte literal bound is skipped,
  instead of failing the whole item.
- Wikimedia reads stay serial but cancellable while they wait for the limiter, stop at once
  when a backoff outlasts the budget, and bound each response body by the request deadline.
  Policy rechecks during a body read run at most four times a second. The local model client
  bounds its response the same way.
- When the question parser's model input exceeds its byte budget, the deterministic parser is
  used. When an answer's input does, the response reports `model_input_exceeds_budget` instead
  of failing.
- The code adapter shortens an over-long symbol or file name and digests an oversized key,
  instead of refusing the whole file. Keys that fit are unchanged.
- `huda core` reports readiness only after its IPC listener is bound.
- The desktop shows a startup failure that happens before its window opens in a window of its
  own, and reports once when a relaunch marker cannot be read.

### Build and tests

- `scripts/test_desktop_assets.py` checks that the Windows application manifest and the model
  manifest carry the Cargo version.
- Regression tests cover each fix above.

### Documentation

- Version 1.2.0 across the manifest, Windows application manifest, docs and templates; the
  security policy now supports 1.2.x.
- `docs/open-decisions.md` records eight confirmed findings that need a maintainer decision:
  - an assertion index migration;
  - code-symbol identity;
  - login entries for a moved app;
  - Windows pipe-name squatting;
  - capture storage growth;
  - relation types in model prompts;
  - invalid assertions within a batch;
  - entities from proposal-only sources.
- The docs describe trimming, replay, credential replacement, expansion stop reasons and the
  persisted backoff. The cosign example takes the release tag as a variable, and the gate
  matrix and Windows notes record that CI builds, tests and signs all four targets.

## 1.1.0 — 2026-10-16

### Fixes

- Provider consent stored by an earlier version stays valid after an upgrade: the stored
  User-Agent keeps the operator contact, and its `Huda/<version>` token names the running
  build. Previously every 1.0.0 policy read back as "not configured" under a new version.
- Relation types are stored under their registered key, so `@01` and `@1` no longer split one
  relation into two identities that hide conflicts from goal coverage.
- `explore`/`search_knowledge` with a query keep matching entities that have no returned
  relation. An `In` condition with no value of the fact's literal type is UNKNOWN, like `Eq`.
- A database error while rechecking a caller is reported as a storage error, not as a revoked
  caller.
- The answer validator checks every marker inside a compound citation such as `[R1, R99]`.
  Model extraction may not attach evidence; technical origin comes from the capture.
- The optional code adapter bounds destructuring-export extraction to 64 nesting levels and 64
  names per declarator, so untrusted input can no longer overflow the Core's stack.
- Provider egress also rejects 192.0.0.0/24, 192.88.99.0/24, 2001::/23 and 6to4 2002::/16.
- The opt-in REST listener survives a client that resets before `accept`, and a Core whose REST
  listener stops shuts down instead of serving IPC alone.
- A filesystem that cannot provide a lock reports `IO_ERROR` instead of claiming that another
  Core or desktop is running. A Core that exits during an on-demand start is reported after one
  second instead of a five-second generic timeout.
- A panicking MCP tool call answers with a JSON-RPC internal error and frees its request slot.
- The desktop offers **Initialize profile** again when a request reports `AUTH_REQUIRED`, for
  example after an interrupted first initialization.

### Dependencies

- rustls 0.23.45 → 0.23.46 (RUSTSEC-2026-0346, -0347, -0348 and -0349, all low severity).
  No other lock entry changed; `cargo audit` is clean.

### Documentation

- Version 1.1.0 across the manifest, Windows application manifest, docs and templates; the
  security policy now supports 1.1.x.
- README notes where `huda` is installed on each OS and builds the "other targets" example for
  the packaged target. Docs record that CI compiles and tests the Windows source (it is still
  not natively qualified), that signing has run on `main`, and that workflow dispatches happen
  on `main`.

### Build, packaging and CI

- Keyless Sigstore signing: once every gate passes, a new `sign` job (the only one with
  `id-token: write`, no code checkout) signs each package and the combined `SHA256SUMS` with
  cosign v3.1.3 and verifies every bundle against the workflow identity. Releases also get one
  `<file>.sigstore.json` per asset. These bundles are not OS code signatures; packages stay
  unsigned/ad-hoc for Gatekeeper/SmartScreen.
- The signing job signs only the packages that the per-target `SHA256SUMS` list, each exactly
  once.
- Release runs are no longer cancelled by a newer run for the same ref; only superseded
  dispatch runs are.
- `actions/download-artifact` v8.0.2 and `sigstore/cosign-installer` v4.1.2, SHA-pinned.

## 1.0.0 — 2026-10-14

First Huda release: product **Huda**, Rust package `huda`, executables `huda` and
`huda-desktop`, application identifier `com.devsolux.huda`.

### Core and relation authority

- One per-user Core, one SQLite authority and one writer behind shared application handlers for
  GUI, CLI, MCP and opt-in REST.
- Typed/n-ary relations with qualifiers, polarity, modality, conditions and optional valid time.
  Evidence is optional; authenticated technical origin is mandatory. History is immutable,
  source-owned withdrawal preserves independent assertions, persistent inference stays disabled.
- Query Core owns GoalSpec coverage/needs; one bounded acquisition controller and one local LLM
  adapter. No model is bundled or downloaded; providers are off until explicitly authorized.
- A failed or interrupted first initialization leaves an empty `huda.db` that the next start
  treats as an unused reservation rather than `DB_INCOMPATIBLE`.
- The deterministic question parser rejects malformed questions as `INVALID_INPUT`; "What depends
  on X?" asks for X's dependents.
- Staleness checks read a capture's revision and expiry once per source per query. `explore` and
  snapshot label caps disclose truncation. `CANCELLED`, `GOAL_ALREADY_MET` and
  `TYPE_REGISTRY_CONFLICT` map to HTTP 409. Cancelling a job keeps `committed_sources`.
- Expansion spends no egress on Wikipedia pages it would discard without a local model.

### Runtime and security

- Unix lock/private socket and Windows DACL/SID-verified named pipe with an exclusive lease;
  common bounded authentication/dispatch; malformed or forged IPC envelopes get a redacted error
  frame. Accepted IPC/REST streams are blocking so socket deadlines hold on macOS/BSD. IPC client
  slots are released by a guard; the client tolerates one second of clock skew.
- Owner/MCP credentials live only in the OS secret store; existing profiles and
  `huda.<profile-fingerprint>` secret entries keep their names.
- Implicit HTTP retries are disabled so provider/Bridge budgets cannot be evaded. Provider
  User-Agent validation derives the package version. The Linux Bridge executable digest uses
  `sha256_hex`.

### Interfaces

- MCP `2026-07-28` stdio with `server/discover`, `resultType`, `cacheScope` and `ttlMs`; no
  `initialize` fallback. OpenAPI `3.1.2` contract export. Null/empty optional model tool-call
  fields are accepted; real tool requests stay forbidden.

### Desktop

- eframe 0.36.2 desktop with tray (tray-icon 0.26.1, KSNI on Linux) and opt-in per-user login
  launch (auto-launch 0.6.0), off by default. One desktop per profile through a desktop lease
  independent of the Core writer lease; a second launch hands off to the running window, and a
  stale activation marker never shows the window on a `--background` start.
- Approved icon as PNG 16–1024, ICO and ICNS. Profile initialization is delegated to the
  packaged `huda` helper; the desktop never opens SQLite.

### Optional code adapter

- Tree-sitter syntax parsing behind the `code-adapter` feature (tree-sitter 0.27.1, 19 grammars).
  It emits normally admitted relations and owns no database, scanner or startup work. Dart
  extraction follows dart-orchard 0.7 (`method_invocation`, cascade and `super.` calls, Dart 3.10
  dot shorthand).

### Build, packaging and CI

- Rust 1.99.0, retained `Cargo.lock` (re-resolved 2026-10-12, 541 packages); exact pins listed in
  `docs/dependency-versions.md`.
- `dev.sh` for native Apple Silicon (pinned rustup toolchain, no global installs). Packaging
  produces macOS `.app`/`.dmg`, Windows per-user Setup `.exe` and portable ZIP, and a Linux
  `.deb`; Windows Run-key paths are quoted.
- Four-target SHA-pinned GitHub workflow on manual dispatch and published `v*` releases. A
  release run fails unless the tag equals `v` plus the Cargo version. The final
  `release-assets` job (the only one with `contents: write`) attaches the test packages and one
  combined `SHA256SUMS` to a maintainer-published release and never replaces an existing asset.
- `SECURITY.md`, issue/PR templates and CODEOWNERS.

### Qualification

Executed on native macOS / Apple Silicon only: formatting, strict Clippy, default/headless/
all-feature tests, SQLite tests, locked release build, helper smoke, ad-hoc `.app`/`.dmg`
packaging, an isolated-HOME desktop launch smoke and `cargo audit`. Intel macOS, Windows and Linux
builds, real login/tray/secret-store sessions, signing/notarization and the G0–G8 gates remain
open; packages are unsigned or ad-hoc test candidates. See `docs/verification/gates.md`.
