# Dependency and CI version record

First verified against upstream release/documentation sources on 2026-10-09. Upgraded on
**2026-10-12**: every direct dependency was re-checked against crates.io, exact pins moved to
the current stable release, compatible ranges re-resolved with `cargo update`, and the release
notes of every changed crate reviewed (see [2026-10-12 upgrade](#2026-10-12-upgrade)). Cargo
1.99.0 re-resolved the committed `Cargo.lock` (541 packages with crates.io checksums, Cargo lock
format 4); on 2026-10-13 it was formatted, linted with `clippy --all-targets --all-features -D
warnings`, tested (42 default-feature, 42 headless and 392 all-feature library tests plus the
desktop and integration tests) and release-built on native `aarch64-apple-darwin` only. Every
exact pin below was the current stable release on crates.io at resolution time. This is not a
license audit or a four-platform compile; `cargo audit` reported no advisories against the
resolved lock (RustSec database of 2026-10-13), and again after the
[2026-10-16 security update](#2026-10-16-security-update). After the
[2026-11-06 security update](#2026-11-06-security-update) it reported no vulnerabilities and six
warnings, listed there. RUSTSEC-2026-0459, published later against the bundled SQLite, is fixed
by the [2026-11-13 security update](#2026-11-13-security-update). After the
[2026-11-13 compatible updates](#2026-11-13-compatible-updates) three warnings remain, listed
there. RUSTSEC-2026-0592, published later against `url`, is fixed by the
[2026-12-04 security update](#2026-12-04-security-update), which lists the four warnings that
remain. The same day the lock was resolved from scratch for the
[2026-12-04 upgrade](#2026-12-04-upgrade); three of those warnings remain, and the same three
after the [2026-12-11 update](#2026-12-11-update), the
[2026-12-22 update](#2026-12-22-update) and the
[2027-01-01 dependency update](#2027-01-01-dependency-update). This is a tool finding, not a security certification.

## Required desktop and shared stack

| Component | Selected version | Primary reference |
|---|---|---|
| Rust | 1.101.0, edition 2024 | https://doc.rust-lang.org/std/ |
| auto-launch | 0.6.1 | https://docs.rs/auto-launch/latest/auto_launch/ |
| tray-icon | 0.29.0 | https://docs.rs/tray-icon/latest/tray_icon/ |
| eframe/egui | 0.38.1, with the `accesskit` and `clipboard` features | https://docs.rs/eframe/0.38.1/eframe/trait.App.html |
| objc2 | 0.6.5, desktop on macOS only | https://docs.rs/objc2/latest/objc2/ |
| sys-locale / unicode-bidi | 0.3.2 / 0.3.18, desktop only | https://docs.rs/sys-locale/latest/sys_locale/ · https://docs.rs/unicode-bidi/latest/unicode_bidi/ |
| ICU4X: icu_locale_core, icu_plurals, icu_decimal | 2.4.0, desktop only | https://docs.rs/icu_plurals/latest/icu_plurals/ · https://docs.rs/icu_decimal/latest/icu_decimal/ |
| pulldown-cmark | 0.13.6, desktop builds only (`build.rs`) | https://docs.rs/pulldown-cmark/latest/pulldown_cmark/ |
| reqwest | 0.13.6 | https://docs.rs/reqwest/latest/reqwest/ |
| keyring | 4.2.0, `v1` facade | https://docs.rs/keyring/latest/keyring/v1/ |
| rusqlite | 0.44.0, bundling SQLite 3.55.0 | https://docs.rs/rusqlite/latest/rusqlite/ |
| serde / serde_json | 1.0.230 / 1.0.158 | https://docs.rs/serde/latest/serde/ · https://docs.rs/serde_json/latest/serde_json/ |
| blake3 / sha2 | 1.8.9 / 0.11.3 | https://docs.rs/blake3/latest/blake3/ · https://docs.rs/sha2/latest/sha2/ |
| getrandom / clap | 0.4.4 / 4.6.10 | https://docs.rs/getrandom/latest/getrandom/ · https://docs.rs/clap/latest/clap/ |
| schemars / httparse | 1.2.3 / 1.10.1 | https://docs.rs/schemars/latest/schemars/ · https://docs.rs/httparse/latest/httparse/ |
| jsonc-parser / toml_edit | 0.35.0 / 0.25.22 | https://docs.rs/jsonc-parser/latest/jsonc_parser/ · https://docs.rs/toml_edit/latest/toml_edit/ |
| Windows bindings / resources | windows-sys 0.101.0 / winresource 0.1.34 | https://docs.rs/windows-sys/latest/windows_sys/ · https://docs.rs/winresource/latest/winresource/ |
| Test fixtures | tempfile 3.27.0 | https://docs.rs/tempfile/latest/tempfile/ |
| Optional `code-adapter` parser | tree-sitter 0.27.3 (grammars below) | https://github.com/tree-sitter/tree-sitter/releases/tag/v0.27.3 |
| Python of the checks and the release | 3.15.3 | https://www.python.org/ |
| Windows installer compiler | Inno Setup 7.1.1 | https://github.com/jrsoftware/issrc/releases/tag/is-7_1_1 |
| AppImage runtime | type2-runtime 20251108 | https://github.com/AppImage/type2-runtime/releases/tag/20251108 |
| Linux build container | Ubuntu 24.04 with rustup 1.29.4 | `packaging/linux/Dockerfile` |

The developer scripts need Python 3.13 or later; `.python-version` names 3.15.3, the current
stable release, which the release workflow installs (see
[2026-11-13 CI and build tools](#2026-11-13-ci-and-build-tools)). Linux retains Ubuntu 24.04 as an explicit
ABI baseline, not a claim it is the latest Ubuntu distribution. Runner labels are selected
for native architecture, not merely an unqualified `-latest` string.

Exact dependency pins satisfy the requested minimum auto-launch/tray versions while avoiding
unreviewed future breaking changes. The optional `code-adapter` grammars are **not required by
the shipped desktop feature set**; they use compatible ranges at their current release lines:
javascript, go, python and css 0.25.0, c 0.24.2, php 0.26.0, bash 0.25.1, swift 0.7.8,
markdown 0.5.4, dart-orchard 0.7.1, typescript 0.23.2, rust 0.24.2, java 0.23.5, cpp 0.23.4,
html 0.23.2, c-sharp 0.25.2, kotlin-ng 1.2.0, ruby 0.23.1 and json 0.24.8. `libc` and optional
`anyhow` retain compatible ranges which the real lock must resolve. The package/MCP/OpenAPI/schema version contracts are
not dependency-update knobs: MCP 2026-07-28 and OpenAPI 3.1.2. The product version is in `Cargo.toml`.

## GitHub actions: current release commits

| Action | Release | Exact commit |
|---|---|---|
| actions/checkout | v7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| actions/setup-python | v7.1.0 | `6d4fd22b20465ccc0f7354476588e8df7c9ca0e0` |
| actions/upload-artifact | v7.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| actions/download-artifact | v8.0.2 | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
| actions/cache | v6.1.0 | `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` |
| actions/attest | v4.2.2 | `1e69f48acb82d1966a394da916b4c1698aa569d6` |
| sigstore/cosign-installer | v4.1.4 | `881c63bd87e38389154debd8331404ce7ca8a3ab` |
| Azure/artifact-signing-action | v2.0.0 | `c7ab2a863ab5f9a846ddb8265964877ef296ee82` |

The installer is told to install cosign **v3.1.7** (`cosign-release`), two patches newer than its
default v3.1.5; it verifies the requested release with its pinned v3.1.5 bootstrap binary, against
the keyless and the KMS Sigstore bundles v3.1.7 publishes. Naming it keeps the choice in this
repository.

Primary references:
- https://github.com/actions/checkout/releases/tag/v7.0.1
- https://github.com/actions/setup-python/releases/tag/v7.1.0
- https://github.com/actions/upload-artifact/releases/tag/v7.0.2
- https://github.com/actions/download-artifact/releases/tag/v8.0.2
- https://github.com/actions/cache/releases/tag/v6.1.0
- https://github.com/actions/attest/releases/tag/v4.2.2
- https://github.com/Azure/artifact-signing-action/releases/tag/v2.0.0
- https://github.com/sigstore/cosign-installer/releases/tag/v4.1.4
- https://github.com/sigstore/cosign/releases/tag/v3.1.7
- https://docs.github.com/en/actions/reference/runners/github-hosted-runners

On 2026-10-16 each pin above was checked against its repository's latest GitHub release and the
tag's commit from `git ls-remote`; every pin is the latest release. `download-artifact` moved
from v8.0.1 to v8.0.2 (HTTP 429 retry handling, `@actions/artifact` 6.3.1); its `action.yml`
still runs on Node 24 and keeps the `digest-mismatch` input. `cosign-installer` v4.1.2 checks
a requested cosign release with its SHA-256-pinned bootstrap binary, against both the
keyless and the KMS Sigstore bundles that cosign v3.1.3 publishes. Python 3.14.8 is still the
newest 3.14 release in the `actions/python-versions` manifest; 3.15.0 is also listed but is
not adopted here. The runner labels `macos-26` (arm64), `macos-26-intel` (x64), `windows-2025`
and `ubuntu-24.04` were checked against `actions/runner-images` on 2026-10-09, and the
`v1.0.0` release run used them on 2026-10-13. This is version-source verification; the
`sign` job passed on a 2026-10-16 `main` dispatch, the `v1.1.0` release run signed and attached
every package, and actionlint was unavailable in the audit environment.
`make audit` reports newer versions of the actions and tools (`scripts/outdated.py`).
Subsequent updates are manual, reviewed changes; no floating action tags, update bots or
automatic merging are used.

## Protocol pins

The MCP `2026-07-28` schema is published upstream (`schema/2026-07-28/schema.json`). It defines
`server/discover`, removes `initialize`, requires `io.modelcontextprotocol/protocolVersion` and
`io.modelcontextprotocol/clientCapabilities` in every request `_meta`, requires `resultType` on
results and `cacheScope`/`ttlMs` on `DiscoverResult` and `ListToolsResult`, and reserves
`-32022` for unsupported protocol versions. Huda's stdio server and Bridge client follow these
definitions; the `cacheScope`/`ttlMs` fields were added during the audit. The server also serves
clients that open with `initialize` in `2025-11-25`, `2025-06-18` or `2024-11-05`, by the schemas in
`schema/<version>/schema.ts` ([API contracts](api-contracts.md)). OpenAPI 3.1.2 is the
published specification at `spec.openapis.org/oas/v3.1.2.html`.

## Compatibility changes applied

The desktop implements current eframe `App::logic` and `App::ui`; hidden tray callbacks request
repaint and close handling only uses fresh UI input. The Linux tray selects KSNI to avoid
introducing an independent GTK event loop. auto-launch explicitly selects CurrentUser,
LaunchAgent and XDG backends rather than its administrative/dynamic defaults.

The one blocking reqwest stack enables the current `query`/`rustls` feature names and disables
implicit retries on every existing client so provider/Bridge accounting remains explicit.
The keyring facade changes call paths, not Huda's persisted credential service or actor names.

Upstream auto-launch 0.6.0 Linux source hardcodes `~/.config` and writes its Exec path directly;
its macOS backend writes plist `<string>` values without XML escaping and its Windows backend
writes `<app_path> <args>` verbatim into the Run value (confirmed by reading the 0.6.0 crate
source). Huda quotes ordinary Linux and Windows paths, rejects unsafe unqualified escaping, and
reports custom XDG config unsupported rather than registering in the wrong location. macOS
XML/path and Windows verbatim-prefix safeguards are in the same small desktop adapter, not a
second startup service. rusqlite 0.42, like 0.40, gates `u64` conversions behind its
`fallible_uint` feature, keyring 4.2's `v1` feature selects the native Keychain, Windows and
Secret Service stores, tray-icon 0.26 requires exactly the `ksni` or `libappindicator` feature on
Linux, and eframe 0.37, like 0.36, drives the desktop through `App::logic`/`App::ui` and needs
its `clipboard` feature for copy and paste; all were confirmed from the resolved crate sources,
and the desktop compiles against them on macOS.

No new backend silently enables network access, model downloads, system startup or publishing.

## 2026-10-12 upgrade

Direct pins moved: serde_json 1.0.151 → 1.0.154, sha2 0.11.0 → 0.11.1, schemars 1.2.2 → 1.2.3
and winresource 0.1.31 → 0.1.34. Optional parser: tree-sitter 0.25.10 → 0.27.1, javascript, go
and python 0.23 → 0.25.0, css 0.23.2 → 0.25.0, c 0.23.4 → 0.24.2, php 0.23.11 → 0.25.1, bash
0.23.3 → 0.25.1, swift 0.6.0 → 0.7.4, markdown 0.3.2 → 0.5.3 and dart-orchard 0.3.2 → 0.7.0.
`cargo update` also moved transitive aws-lc-rs 1.18.2 / aws-lc-sys 0.46.0, cc 1.8.0, syn 3.0.9,
uuid 1.28.0, smallvec 1.16.3, litrs 1.0.1 and unicode-ident 1.0.27. No package was added or
removed. Every other direct dependency was already current, and Rust 1.99.0 is the latest
stable release.

sha2 0.11.1, schemars 1.2.3 and winresource 0.1.34 were published on the day of the upgrade.
They were adopted after reading their release notes or source diffs rather than after a
waiting period.

Release-note findings and the changes they required:

- **tree-sitter 0.26/0.27** (breaking Rust API): `Node::{child, named_child}` take `u32` and
  `child_count` returns `u32`, while `named_child_count` still returns `usize`; progress
  callbacks return `ControlFlow<()>`; `set_timeout_micros` and other deprecated functions are
  removed; 0.27 also fixes several memory-safety issues. A crate-local `NamedChildAt` keeps the
  `0..named_child_count()` walks in one index type with a checked conversion, and the parse
  deadline callback returns `ControlFlow::Break` once the deadline passes.
- **tree-sitter-dart-orchard 0.4–0.7** restructured the AST. Calls are `method_invocation`
  nodes instead of a flat `identifier` + `selector(argument_part)` pair, and signatures are
  paired with their bodies in `function_declaration` / `method_declaration`. Call extraction
  handles `method_invocation` and the residual flat form (`getFn()()`), and the doc-comment
  climb includes the new wrappers. Dart symbol names, spans and signatures, which feed
  `code:DEFINED_IN` canonical keys, are unchanged. New are cascade and `super.` call candidates,
  and Dart 3.10 dot-shorthand files that now parse without errors, so the malformed-input
  gate no longer refuses them.
- **Other grammars**: a differential run of the old and new locks over an 88-file,
  19-language corpus produced byte-identical symbols, relations and parse-error status for
  every language except Dart, whose only differences are the improvements above.
- **schemars 1.2.3** puts an internally tagged enum's tag first in its schema. The regenerated
  `huda contracts` output was byte-identical to the OpenAPI snapshot recorded at the time.
- **winresource 0.1.32–0.1.34** (Windows-only build dependency) speeds up Windows SDK
  discovery, adds per-binary `compile_for` and fixes host-GNU/target-MSVC builds. `compile()`
  still passes the compiled `.res` to every binary through `rustc-link-arg`, under a new file
  name. Not compiled here: there was no Windows host.
- **aws-lc-sys 0.46.0** (via rustls) moves to AWS-LC 5.11.0: non-canonical Ed25519 public keys
  are rejected, ChaCha20-Poly1305 key material is zeroized, and ML-KEM CPU detection no longer
  faults on AVX2-without-BMI2 x86-64 CPUs.
- serde_json, sha2, cc, syn, uuid, smallvec, litrs and unicode-ident: bug fixes and additive
  features only. sha2 raised its MSRV to 1.88, below the pinned 1.99.0.

## 2026-10-16 security update

`cargo audit` against the RustSec database of 2026-10-16 reported four low-severity advisories
in the transitive **rustls 0.23.45** (via reqwest): RUSTSEC-2026-0346 (`Debug` output of client
session values exposes TLS secrets), RUSTSEC-2026-0347 (buffered data sent to the outer server
after an ECH rejection), RUSTSEC-2026-0348 (Brotli certificate decompression can allocate up to
1 GiB before authentication) and RUSTSEC-2026-0349 (an unauthenticated ServerHello can downgrade
later connections to classical key exchange). `cargo update -p rustls --precise 0.23.46` moved
only that package; the committed lock changes no other entry, and `cargo audit` then reported no
advisories. No direct pin changed.

## 2026-11-06 client configuration editors

`huda mcp clients` edits other products' JSON and TOML files without disturbing comments, order
or formatting, which neither `serde_json` nor a hand-written splice does safely. jsonc-parser
0.34.0 is new to the lock, the current release, MIT, with its `cst` feature only and no
dependencies or build script. toml_edit was already locked as a transitive dependency, so the
direct pin stays at 0.25.17 rather than the newer 0.25.18, and the lock gains no second version;
this is the one pin here that was not the current release when set. Its `display` feature adds
only `toml_writer`, already locked. No other package changed.

## 2026-11-06 security update

`cargo audit` against the RustSec database of 2026-11-06 reported three advisories in transitive
packages, all already in the lock at the previous commit. The lock moves only these three; no
direct pin changed.

| Advisory | Package | Reached through | Fix |
|---|---|---|---|
| RUSTSEC-2026-0382, distrusted intermediates may be accepted | rustls-webpki 0.103.15 → 0.103.16 | reqwest, on provider access | Refuses eight named emSign intermediates anywhere in a chain |
| RUSTSEC-2026-0383, trust in distrusted emSign intermediates | webpki-root-certs 1.0.9 → 1.0.11 | rustls-platform-verifier | Removes three emSign roots |
| RUSTSEC-2026-0385, non-constant-time masks and `u128` comparisons | ctutils 0.4.3 → 0.4.8 | digest, under sha2 and hmac | Hardens mask generation; the `u128` part applies to 32-bit targets only, and Huda ships none |

The published archives were read as source diffs before adoption, and their SHA-256 sums match
the lock. None adds a dependency, a build script or `unsafe`, and ctutils still has no file,
network or process access. ctutils 0.4.4 was the first fixed release. 0.4.8 was taken for its
further hardening of 32-bit targets, and also brings a `primitives` module that Huda does not
call; it was four days old, adopted on that reading rather than after a waiting period.

`cargo update` also moved tempfile's `getrandom` range from 0.4.3 to 0.3.4, unrelated to these
fixes. That one line was set back, and `--locked` accepts the result.

Six warnings remain and are not vulnerability findings: zbus_names, zvariant and zvariant_derive
are unmaintained (RUSTSEC-2026-0371, -0370, -0372); tokio 1.53.2 is marked unsound, because
`AsyncFd::new` and related constructors violate I/O safety (RUSTSEC-2026-0386); async-executor
1.14.0 and clipboard-win 5.4.1 are yanked. All were left as they are.

## 2026-11-06 accessibility bridge

eframe's `accesskit` feature gives the desktop a screen-reader bridge. No pin changed: it adds
`accesskit_winit` 0.32.2 under the existing eframe, which is the only existing package whose
dependencies moved, and nothing was removed. The lock gains 27 packages at the versions eframe
0.36.2 requires, and each platform compiles only its own: `accesskit_macos`, `accesskit_windows`
with the `windows` 0.62 family, or `accesskit_unix` with `atspi`, `zbus_xml`, `zbus-lockstep` and
`phf`. `accesskit_consumer` appears at 0.35, 0.36 and 0.38 because those adapters pin different
lines. The bridge talks only to the local accessibility service, never to the network.

## 2026-11-13 security update

`cargo audit` against the RustSec database of 2026-11-13 reported one vulnerability:
RUSTSEC-2026-0459 (CVE-2026-119375) in the SQLite that libsqlite3-sys 0.38.2 bundles (3.53.2).
Before SQLite 3.54.0, a database opened together with a `-wal` file of a different page size can
return uninitialized page-cache memory to ordinary queries. The vector is local: a crafted
database and `-wal` pair has to be opened. libsqlite3-sys 0.39.0 is the first fixed release and
only rusqlite 0.41 and later depend on it, so the direct pin moves rusqlite 0.40.2 → 0.42.0,
which bundles SQLite 3.54.1 through libsqlite3-sys 0.40.0. `cargo update -p rusqlite --precise
0.42.0` moved four lock entries: rusqlite, libsqlite3-sys, and the wasm-only rsqlite-vfs 0.2.0
and sqlite-wasm-rs 0.6.3, which no native target compiles. Nothing was added or removed.

Release-note findings (0.41.0, 0.41.1 and 0.42.0):

- **Breaking API changes** that Huda does not reach: `Statement::column_names`, `columns` and
  `columns_with_metadata` return iterators, zero blobs take a `u64` length, aggregate and window
  functions need `Send`, and `RawValue` is new. Huda's calls (`pragma_update` and
  `pragma_query_value` on the main schema, `set_limit`, `backup::Backup::step`, transactions
  and queries) keep their signatures, and no source line changed.
- 0.41 checks a pragma name against `pragma_list`, but only with its `extra_check` feature,
  which Huda does not enable; otherwise a name is checked to be an identifier, as before
  (confirmed in the 0.42.0 source, `src/pragma.rs`).
- The `bundled`, `backup`, `limits` and `fallible_uint` features are unchanged, and the default
  features are still `cache` and the wasm-only `ffi-sqlite-wasm-rs`. The bundled build no longer
  sets `SQLITE_ENABLE_MEMORY_MANAGEMENT`, which only `sqlite3_release_memory` uses; Huda never
  calls it. The minimum SQLite is 3.45.3, below the bundled 3.54.1.
- `Connection::backup` now takes a progress callback like `restore` (`NO_PROGRESS` for none).
  Huda copies with `backup::Backup::new` and `step`, whose code is unchanged apart from a
  pattern.
- Fixes: use-after-free from safe code in `trace_v2`, `busy_handler` and `Session::apply`,
  `Connection::serialize`, a panic in zero-argument deterministic scalar functions, and leaks on
  error paths. Huda uses `busy_timeout`, not `busy_handler`, and none of the others.

`cargo audit` then reports no vulnerabilities. With the pinned Rust 1.99.0 on native
`aarch64-apple-darwin`, `make check` passed: formatting, Clippy with `-D warnings` for all targets
and features, the SQL and desktop-asset scripts, and the default (150 library tests), headless
(149) and all-feature (502 library and 60 desktop) test runs, each with the 6 interface-contract
and 10 MCP-client integration tests.

## 2026-11-13 compatible updates

The toml_edit pin moves 0.25.17 → 0.25.19, the current release; `cargo update` moves the locked
copy too, so the lock still holds one toml_edit. Its 0.25.18 and 0.25.19 releases only speed up
serialization and report a deserializer `size_hint`; the `mcp_clients` tests, which edit TOML
client files and read them back, pass. `cargo update` then moved 78 packages within their
compatible ranges, 19 of them by a minor version, and nothing else needed setting back (tempfile
keeps `getrandom` 0.4.3). Every other direct pin was already current; eframe 0.37 is a breaking
release and is not part of this step.

It adds three packages, none with a build script or file, network or process access, each by a
known maintainer and MIT or Apache-2.0: **arc-swap** 1.9.5 and **crossbeam-queue** 0.3.14, which
ksni 0.3.7 (the Linux tray) now uses, and **utf_types** 1.0.0, which utf8_iter 1.1.0 (under
`url`/`idna`) now uses. Their own dependencies, rustversion and crossbeam-utils, were already
locked. The `windows-sys` 0.60 family (ten packages) is removed: nothing requires it any more.

Release-note findings:

- **tokio** 1.53.2 → 1.54.1 (under reqwest) includes the 1.53.3 fix for RUSTSEC-2026-0386
  (`AsyncFd::new` I/O safety) and raises its MSRV to 1.85; 1.54.1 reverts a timer change of
  1.54.0. **rustix** 1.1.6 fixes RUSTSEC-2026-0486 (xattr reads of a zero-length buffer).
  async-executor 1.14.1 and clipboard-win 5.4.3 replace the two yanked releases.
- **webpki-root-certs** 1.0.12 removes seven roots that Mozilla distrusted or limited to email:
  Buypass Class 2 and Class 3, DigiCert Trusted Root G4, QuoVadis Root CA 1 G3 and 3 G3, and
  Certigna Root CA. **rustls-webpki** 0.103.17 and **rustls-pki-types** 1.16 add accessors only.
  **aws-lc-sys** 0.47.0 moves to AWS-LC 5.12.0 under **aws-lc-rs** 1.19.0, which adds cipher
  modes, a self-test API and `Clone` for key pairs.
- **cc** 1.8.0 → 1.11.2 builds the bundled SQLite and the tree-sitter grammars. The compile
  commands for tree-sitter's `lib.c` and the Rust grammar's `parser.c` were compared under both
  versions and are identical on macOS; 1.11.0 passes `-march=x86-64` to GCC on x86-64 Linux,
  which only names the baseline instruction set. 1.11.2 was published on the day of this update.
- **tree-sitter** 0.27.2, **tree-sitter-md** 0.5.4 and **tree-sitter-dart-orchard** 0.7.1:
  patch releases of the optional parser.
- **icu** 2.4 (under `idna`, which maps host names in URLs) moves its data to Unicode 18 and
  CLDR 49, so internationalized host names follow the newer mapping tables.
- uuid 1.29 (`NonNilUuid` constructors), toml 1.2 (serializer speed; Windows resource build
  only), arboard 3.7 (clipboard error and `text/uri-list` fixes), async-lock 3.5 and zcheapstr
  1.2 add features and fixes. utf8_iter 1.1 moves its UTF-8 sequence types into utf_types.

`cargo audit` then reports no vulnerabilities and three warnings: zbus_names, zvariant and
zvariant_derive are unmaintained (RUSTSEC-2026-0371, -0370, -0372). They come with the Linux
tray and accessibility bus and were left as they are. `make check` passed with Rust 1.99.0 on
native `aarch64-apple-darwin`, with the same test counts as above. In the first runs, under a
load average near 30 from unrelated processes on a 10-core machine, the all-feature test
`rust_cfg_nested_past_the_cap_is_production_and_does_not_overflow` hit its 5-second parse
deadline. With the same lock it then passed in about one second in seven runs, including a full
`make check`, with tree-sitter 0.27.1 or 0.27.2 and cc 1.8.0 or 1.11.2 alike.

## 2026-11-13 eframe 0.37

The eframe pin moves 0.36.2 → 0.37.0, the current release. `cargo update -p eframe --precise
0.37.0` moved 22 packages, the egui family (ecolor, emath, epaint, egui, egui-winit, egui_glow,
egui-wgpu) and the AccessKit adapters (accesskit 0.25.2, accesskit_winit 0.34.2, macOS 0.27.2,
Windows 0.35.2, Unix 0.24.1) among them. `accesskit_consumer` is now one version, 0.39.2, instead
of 0.35, 0.36 and 0.38. Ten packages are new:

- Linux only, for the Wayland clipboard: egui-winit 0.37's `wayland` feature now also enables
  arboard's `wayland-data-control`, which adds **wl-clipboard-rs** 0.9.5, **os_pipe** 1.2.3,
  **tree_magic_mini** 3.2.2 and, under it, **nom** 8.0.0, **petgraph** 0.8.3 and **fixedbitset**
  0.5.9. None has a build script or network access, and only os_pipe's own tests start processes.
  tree_magic_mini reads the freedesktop MIME database (`XDG_DATA_DIRS`, `/usr/share/mime`) when
  asked to detect a type.
- **accesskit_ios** 0.2.2 (iOS only, never compiled here), **send_wrapper** 0.6.0 (eframe),
  **unicode-properties** 0.1.5 (epaint) and a second **foldhash**, 0.1.5, for hashbrown 0.15.
  Licenses are MIT, Apache-2.0, Zlib or Unicode-3.0.

Release-note findings and the changes they required:

- **Clipboard.** eframe 0.37 made the clipboard an optional, default-on `clipboard` feature.
  eframe 0.36 always enabled egui-winit's clipboard, but Huda builds eframe without default
  features, so the bare version change would have dropped copy and paste: **Copy JSON**, the
  copy action of the AI client rows and every paste into a text field. The pin now names
  `clipboard`, and arboard links on macOS, Windows and Linux (smithay-clipboard too on Linux), as
  before.
- **Not adopted:** the new default `system_fonts` feature, which loads system fonts at run time
  for characters the bundled fonts lack (colored emoji, CJK and other scripts). Huda loads its
  own macOS system faces in `desktop/theme.rs`; text it cannot draw is unchanged from 0.36. `links`
  stays off, as before.
- **Renames** (the old names are deprecated, and Clippy runs with `-D warnings`): `WidgetType` is
  `Role`, an alias of `accesskit::Role`; `Ui::id` is `Ui::scope_id`; `Id::new` is `Id::unique`,
  which hashes the same way. `WidgetType::SelectableLabel` has no `Role` of its name, and the
  sidebar rows and graph nodes now give `Role::Button`, the role 0.36 derived from it;
  `WidgetType::Checkbox` is `Role::CheckBox`. The accessibility tests read the same roles.
- **Modal dialogs.** egui 0.37 gives a `Modal`'s area the `Dialog` role of its own, unnamed and
  not modal, so a sheet reached a screen reader as an unnamed dialog around the named, modal one
  (`a_sheet_is_a_modal_dialog_and_focus_lands_on_cancel` failed). The sheet's area is set back to
  a plain container, as every `Ui` was in 0.36, and the sheet is again one dialog, named, modal
  and focused on Cancel.
- **Panels.** The sidebar and content panels are now `Pane` nodes, which were plain containers;
  the sidebar keeps its named `Navigation` node inside. A dump of every area's tree found no other
  unnamed landmark. Text fields add `TextRun` children for AccessKit text editing.
- **Style.** The new default style (roomier buttons, larger corner radii, other grays) changes only
  values `desktop/theme.rs` sets itself: button padding, control height, corner radii and the
  fills and text of every widget state. Huda's look does not change; this was compared in the
  style sources, not on a screen.
- Not reached by Huda: the screenshot command's callback, the `AsId` removal, `Panel`
  constructors taking `impl AsIdSalt` (string ids still fit), `ComboBox` built from atoms and the
  experimental theme plugins.

`make check` passed with Rust 1.99.0 on native `aarch64-apple-darwin`: 150 default, 149 headless
and 502 all-feature library tests, and the 60 desktop tests. The window itself was not opened,
and nothing was heard with a real screen reader.

## 2026-11-13 Rust 1.100.0

`rust-toolchain.toml` moves from 1.99.0 to 1.100.0, released on 2026-11-12. The point release
1.99.1 fixed a miscompilation of FFI `bool` return values on x86-64, a target Huda ships for
macOS, Linux and Windows and on which it calls SQLite, libc and Windows over FFI; 1.100.0
includes that fix. `rust-version` stays 1.99: nothing here needs a newer compiler.

Release-note findings: the never type is stable and its fallback is `!` on every edition,
`Infallible` is an alias of `!`, closures capture variables used in `if let` more precisely, and
the standard library moves to Unicode 18. Cargo gains `[lints.cargo]` with an unused-dependency
lint, minimum-publish-age settings (dependency cooldowns), and a new layout for intermediate
build files; final binaries stay where they were, and Huda's tests and packaging look only at
those. None of it changed a line here: with 1.100.0, rustfmt reformats nothing, Clippy (0.1.100)
and Cargo report no new warning, and `make check` passed with the same test counts on native
`aarch64-apple-darwin`. The release build of `huda` and `huda-desktop` with the `desktop`,
`rest` and `code-adapter` features also passed.

One finding predates this change. On the development Mac the toolchain's `rust-objcopy` cannot
load `libLLVM.dylib` (its rpath, `@loader_path/../lib`, names a folder without it), so
`strip = true` warns and leaves release binaries unstripped. Rust 1.99.0 and 1.100.0 fail the
same way on a one-line crate, so it is not caused by the update. CI runners were not checked.

## 2026-11-13 CI and build tools

Each action pin was checked against its repository's latest release and the tag's commit from
`git ls-remote`. checkout v7.0.1, upload-artifact v7.0.2 and download-artifact v8.0.2 are still
the latest releases, and so is the gitleaks image (v8.30.1). Two actions and three tools move:

- **actions/setup-python** v7.0.0 → v7.1.0 (`6d4fd22b`): optional `mirror` and `mirror-token`
  inputs, which Huda does not set, clearer errors and updated dependencies. It still runs on
  Node 24.
- **sigstore/cosign-installer** v4.1.2 → v4.1.3 (`756fe2d2`), whose only change is the default
  cosign v3.1.4; the release job names **cosign v3.1.4** (was v3.1.3). cosign 3.1.4 deprecates
  `--use-signing-config` and fixes bundle verification and signing details; the release job uses
  only `sign-blob --yes --bundle` and `verify-blob` with identity, issuer and workflow-SHA
  checks, which are unchanged.
- **Python** 3.14.8 → 3.15.2 for CI and release jobs. 3.15 was a release candidate when 3.14.8
  was chosen; 3.15.2 is its second bug-fix release, and `actions/python-versions` has builds for
  all four runners (macOS arm64 and x64, Windows x64, Ubuntu 24.04 x64). 3.15 makes UTF-8 mode
  the default (PEP 686). Some script reads and subprocess outputs name no encoding; on the
  Windows runner they are now decoded as UTF-8, which the repository files are, instead of the
  ANSI code page, and on macOS and Linux nothing changes. `check_sqlite.py`,
  `test_desktop_assets.py`, `check_native_host.py` and `smoke_binary.py`, and
  `package_desktop.py --help`, ran under Python 3.15.2 and 3.14.10 with deprecation warnings as
  errors. That found one call passing `re.split`'s `maxsplit` by position, deprecated since
  3.13; it now names it.
- **Inno Setup** 7.1.0 → 7.1.1 for the Windows installer. It fixes 64-bit installers announcing
  the wrong checked state of list items to screen readers (broken since 7.0.0), restores normal
  paths for sign tools, and adds translations. The release is immutable, and its one x64
  installer has the SHA-256 digest that `install_inno.ps1` checks
  (`8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0`); the Authenticode
  publisher check runs on the Windows runner only.

`make check-workflows` and `test_desktop_assets.py` pass. The workflows themselves have not run
with these pins yet.

## 2026-12-04 security update

`cargo audit` against the RustSec database of 2026-12-04 reported one vulnerability:
RUSTSEC-2026-0592 (GHSA-hrj5-67jp-wqp9, published 2026-11-20) in **url** 2.5.8. Before 2.5.9,
`Url::origin()` on a `blob:` URL took the origin of the URL in its path whatever its scheme, so
nested `blob:` URLs recursed until the stack overflowed. url is not a direct dependency: reqwest
0.13.5 and tower-http 0.6.11 (under reqwest) use it, and neither calls `origin()` (checked in
their sources), nor does Huda. `cargo update -p url --precise 2.5.9` moved two lock entries,
url 2.5.8 → 2.5.9 and **form_urlencoded** 1.2.2 → 1.2.3, which url 2.5.9 requires. Nothing was
added or removed; percent-encoding stays at 2.3.2, the version form_urlencoded 1.2.3 asks for.

Source findings (the crates' own diffs, 2.5.8 → 2.5.9 and 1.2.2 → 1.2.3):

- `origin()` takes the inner origin of a `blob:` URL only for `http`, `https` and `file`, as the
  URL Standard does; anything else is opaque. That is the fix.
- Removing `..` segments searches the path only, not the scheme and authority, so a path of
  many `..` segments no longer parses in quadratic time.
- The path percent-encode set follows the URL Standard and now includes `^`. Huda builds
  Wikimedia request paths with `path_segments_mut`, so a `^` in a page key is sent as `%5E`,
  which the server decodes the same way. Query encoding, which the REST adapter and the
  Wikimedia parameters use, is unchanged.
- A backslash after a port is a path separator only for special schemes, and the parsing of a
  `file:` URL with a host and a Windows drive letter changed. Huda parses only `http` and
  `https` URLs.
- form_urlencoded's `Serializer::for_suffix` clamps a start position past the end of the
  string instead of panicking; Huda reaches it only through `query_pairs_mut`, which passes a
  valid position.

`make ci` passed on native `aarch64-apple-darwin`: 150 default, 149 headless
and 502 all-feature library tests, with the desktop and integration tests;
`desktop-file-validate` was not installed and did not run. Correction: that run used Homebrew's
Rust 1.100.1, which came first on `PATH`, not the pinned 1.100.0; `make ci` now refuses a `rustc`
other than the pinned one. `make security` passed: gitleaks
found no leak in the history, trivy no vulnerability, and actionlint and zizmor no finding.
`cargo audit` reports no vulnerability and four warnings: the unmaintained **zbus_names** 4.3.5,
**zvariant** 5.15.1 and **zvariant_derive** 5.15.1 (RUSTSEC-2026-0371, -0370 and -0372, under
the Linux tray and accessibility bus, as before), and **pin-project-lite** 0.2.17, yanked since
the 2026-11-13 update and left as it is here.

## 2026-12-04 upgrade

A fresh start: `target/` and `Cargo.lock` were deleted. Every direct dependency was checked
against crates.io with `cargo info`. Cargo 1.100.1 then resolved the lock from scratch: 570
entries, lock format 4, `cargo metadata --locked` clean.

**Toolchain and edition.**
- `rust-toolchain.toml` pins Rust 1.100.1 (was 1.100.0).
- The crate moves to edition 2024 with `rust-version = "1.100"`.
- rustfmt's 2024 style reformatted 66 files.
- Clippy turned 111 nested `if let` blocks into let chains and removed four `let x = …; x`
  tails.
- Edition 2024 drops a tail expression's temporaries before the block's locals. Each of the four
  places it warned about was reviewed:
  - `JobSlot` now releases its counter after the cancellation lock rather than under it.
  - The other three drop nothing that another value depends on.
- Rust 1.100 APIs replace hand-written code:
  - `core::mem::DropGuard` replaces the client-slot guards of the IPC and REST listeners.
  - `str::trim_prefix` / `trim_suffix` replace six `strip_…(…).unwrap_or(…)` uses.
  - `Vec::from_fn` builds the graph tests' fixtures.
- Huda has no `Infallible` to replace with `!`, and no boolean flip for `bool::toggle`.

**Version strings and lints.**
- Exact pins keep their `=` and move to the current release.
- The plain grammar requirements are written as major or `0.minor` ranges: c-sharp `0.24`,
  kotlin-ng `1`, ruby `0.23`, php `0.25`, swift `0.7`, dart-orchard `0.7`, bash `0.25` and
  json `0.24`.
- `libc` stays `0.2`, because its 1.0 is still an alpha.
- `[lints.cargo] unused_dependencies = "warn"` is on. It reports nothing, and neither does
  cargo-machete.
- The rules are kept in
  [`.agents/skills/dependency-and-runtime-standards`](../.agents/skills/dependency-and-runtime-standards/SKILL.md).

**Release-note findings for the breaking upgrades.**
- **eframe/egui 0.37.0 → 0.38.0**
  - `Visuals::code_bg_color` became `Visuals::code.bg_color`, part of a new `CodeVisuals`.
    Inline code is now padded and rounded.
  - `CollapsingHeader` takes atoms; the results view's `format!` title converts unchanged.
  - Grids are striped by default, but Huda draws no `Grid`.
  - Single-line text fields centre their text vertically.
  - The `accesskit`, `clipboard`, `default_fonts`, `glow`, `x11` and `wayland` features are
    unchanged. The MSRV is 1.95.
- **tray-icon 0.26.1 → 0.28.0 (muda 0.21.2 → 0.22.1)**
  - `MenuEvent::set_event_handler` takes an `Arc` handler and returns the previous one. The tray
    passes `Arc::new(…)` and clears it with `None`.
  - An RGBA icon is still scaled to the menu-bar height on macOS, so the tray icon looks the
    same.
  - The `ksni` feature is unchanged.
- **rusqlite 0.42.0 → 0.43.0**
  - SQLite stays 3.54.1 (libsqlite3-sys 0.40.0).
  - Empty or comment-only SQL is now rejected. Huda runs no such statement.
  - The four use-after-free fixes are in the session, column-metadata and array APIs, which
    Huda's features (`bundled`, `backup`, `limits`, `fallible_uint`) don't enable.
- **auto-launch 0.6.0 → 0.6.1**
  - It now escapes the path in the LaunchAgent plist, quotes each XDG `Exec` argument and quotes
    the executable in the Windows Run value. Huda's own quoting is removed, because on Linux it
    would have been quoted twice.
  - macOS paths with `&`, `<`, `>`, `"` or `'` are no longer rejected. The crate's own test of
    that escaping, which checks the generated plist with Apple's `plutil`, passed natively here.
  - The Linux escape and field-code characters stay rejected until auto-launch's escaping of
    them is qualified on Linux.
  - The Windows Run value is unchanged (`"<path>" --background`), so the uninstaller's match
    still applies.
  - `is_enabled` still only checks that the entry exists, so `desktop/startup.rs` reads the entry and
    compares its program itself (2027-01-01).
- **windows-sys 0.61.2 → 0.101.0**
  - The bindings were regenerated for Rust 2024 with updated linking. Its MSRV is 1.85.
  - All nine features Huda enables still exist, and so does every function and constant it
    imports (checked in the crate source).
  - It is not compiled here; the release workflow's Windows checks are its first build.
- **tree-sitter-c-sharp 0.23.5 → 0.24.0**
  - C# 14 extension declarations and file-based app directives now parse.
  - Some code parses to a different tree.
  - The node kinds Huda reads (declarations, `using` directives, local functions) still exist.
    The C# parser and relation tests pass.

**Compatible updates.**
- Direct dependencies: blake3 1.8.9, sha2 0.11.3, clap 4.6.10, jsonc-parser 0.34.2 and
  toml_edit 0.25.21.
- Under them, among others: rustls 0.23.48, hyper 1.13.0, http 1.6.0, cc 1.13.0, zerocopy 0.8.66
  and pin-project-lite 0.2.19, which replaces the yanked 0.2.17.

**Python.**
- The developer scripts need Python 3.13 or later. [`.python-version`](../.python-version) names
  3.15.2, the Python the release uses.
- `make` and `./dev.sh` use that Python when it is installed. `make ci` refuses an older Python,
  and a `rustc` other than the pinned one.
- `from __future__ import annotations` is gone.
- `check_sqlite.py` closes its backup connection.
- Packaging and the smoke test read the target directory from `cargo metadata`.
- Ruff, mypy and pytest are not installed here. The scripts are checked by running them, with
  `-W error -X dev` on 3.13 and 3.15.

**Verification.**
- `make ci` passed with the pinned Rust 1.100.1 on native `aarch64-apple-darwin`:
  - formatting and strict Clippy on all targets and features;
  - the source, SQLite and desktop-asset checks on Python 3.15.2;
  - 150 default, 149 headless and 502 all-feature library tests, with the 61 desktop tests and
    the integration tests.
- `desktop-file-validate` is not installed, so it did not run.
- `make security` passed: gitleaks found no leak, trivy found no vulnerability, and actionlint and
  zizmor found nothing.
- `cargo audit` (1597 advisories) reports no vulnerability and three warnings: the unmaintained
  **zbus_names** 4.3.5, **zvariant** 5.15.1 and **zvariant_derive** 5.15.1. They are
  RUSTSEC-2026-0371, -0370 and -0372, under the Linux tray and accessibility bus.
- Windows, Linux and Intel macOS were not built here. The release workflow's `checks` job is
  their first build with this lock.

## 2026-12-04 release workflow and operating-system signing

Each action pin was checked against its repository's latest release and the tag's commit from
`git ls-remote`. checkout v7.0.1, setup-python v7.1.0, upload-artifact v7.0.2 and
download-artifact v8.0.2 are still the latest releases; so are Inno Setup 7.1.1 and Python
3.15.2 in `actions/python-versions`.

- **sigstore/cosign-installer** v4.1.3 → v4.1.4 (`881c63bd`): its default and bootstrap cosign
  become v3.1.5, and it bumps its own setup-go.
- **cosign** v3.1.4 → v3.1.6 for the `sign` job. 3.1.6 fixes GHSA-2x42-5f92-cm4x (a tampered
  local OCI layout), GHSA-vv3j-mww7-7h5p and GHSA-m887-h3mp-ww97 (the old attestation format)
  and GHSA-8984-84r5-8mvx (`cosign verify` predicate types). The job only runs
  `sign-blob --yes --bundle` and `verify-blob` with identity, issuer and workflow-SHA checks,
  which none of them affect. The installer verifies v3.1.6 with its v3.1.5 bootstrap against
  both Sigstore bundles that v3.1.6 publishes (`cosign-linux-amd64.sigstore.json` and
  `-kms.sigstore.json`).
- **Runners** stay `macos-26`, `macos-26-intel`, `windows-2025` and `ubuntu-24.04`. `ubuntu-26.04`
  is now `ubuntu-latest`, but the Linux build stays on 24.04, the glibc baseline of the `.deb`,
  and actionlint 1.7.12, its latest release, does not know the 26.04 label yet.
- **Workflow:** the build job now hands its two smoke-tested binaries to a new `package` job,
  which packages them on a fresh runner and signs them for the operating system when the
  `signing` environment holds the credentials (`docs/desktop-build.md`, Operating-system
  signing). `make check-workflows` allows those credentials and no other stored secret.

**Verification.**
- `make ci` passed with the pinned Rust 1.100.1 on native `aarch64-apple-darwin`, with the
  same test counts as the upgrade above; the desktop-asset tests now include the workflow's
  secret and job rules and the signing-credential parsing, and pass on Python 3.13 and 3.15.2.
- `make security` passed: gitleaks found no leak in 32 commits, trivy and `cargo audit` found no
  vulnerability (the same three unmaintained-crate warnings), and actionlint and zizmor, with
  its online audits, found nothing.
- `make check-workflows` refused a copy of the workflow that reads an unlisted secret,
  `toJSON(secrets)`, `secrets[…]` or `secrets: inherit`.
- `package_desktop.py --sign-from-env` with empty credentials made the ad-hoc signed app here
  (`--format app`) and named the fallback in the job summary; partly set credentials were
  refused before anything was packaged. Here `hdiutil create` fails with "No space left on
  device" for these debug-sized binaries with the committed script as well, so no DMG was made
  locally.
- Developer ID signing, notarization and Authenticode need real credentials and the macOS and
  Windows runners; they have not run yet.

## 2026-12-11 update

A routine update: `cargo clean`, then `cargo update` on the committed lock (570 entries before
and after, `cargo metadata --locked` clean). Every direct dependency was checked against
crates.io with `cargo info`; the toolchain, actions and tools were checked against their
latest releases.

**Why now.** serde 1.0.229 was yanked, so `cargo update` refused to resolve until its exact pin
moved. The `--locked` builds were not affected.

**Direct pins.**
- **rusqlite** 0.43.0 → 0.44.0, the only breaking move. It bundles SQLite 3.55.0 through
  libsqlite3-sys 0.41.0 (was 3.54.1, 0.40.0). The release notes change virtual tables,
  `ToSql`'s internals, user-function auxiliary data and error codes; Huda uses none of them and
  compiled unchanged. rusqlite now respects `SQLITE_LIMIT_LENGTH` in more places, which Huda
  sets to 16 MiB in `src/storage/mod.rs`.
- **SQLite 3.55.0** adds `SQLITE_LIMIT_CTES` against hostile SQL, and `PRAGMA integrity_check`
  and `quick_check` find surplus partial-index entries and out-of-order WITHOUT ROWID keys. Its
  CLI changes don't reach Huda.
- **serde** 1.0.229 → 1.0.230: replaces the yanked release and aligns serde's `rust-version`
  with serde_derive's.
- **serde_json** 1.0.154 → 1.0.157: arbitrary-precision and error-message fixes, and two
  `RawValue` fixes. No crate in Huda's graph enables `raw_value`.
- **getrandom** 0.4.3 → 0.4.4: `CCRandomGenerateBytes` on macOS instead of `getentropy`, and
  r-efi 7 for UEFI.
- Every other direct dependency was already at its latest release; `libc` stays `0.2` while its
  1.0 is an alpha.

**Other locked packages.** 34 moved. Three cross a breaking version, all for targets Huda doesn't
ship: accesskit_ios 0.3.0, r-efi 7.2.0 (UEFI) and sqlite-wasm-rs 0.7.0 (WebAssembly).
Among them are hyper 1.13.1, hyper-util 0.1.22, cc 1.14.0, muda 0.22.2, the accesskit adapters
(accesskit_unix 0.24.2, accesskit_macos 0.27.3, accesskit_windows 0.35.3) and ctutils 0.4.9.

**Toolchain, CI and tools.**
- Python 3.15.2 → 3.15.3 in `.python-version`, so CI and the release install it too.
- Rust 1.100.1 is still the latest stable. checkout v7.0.1, setup-python v7.1.0,
  upload-artifact v7.0.2, download-artifact v8.0.2, cosign-installer v4.1.4, cosign v3.1.6 and
  Inno Setup 7.1.1 are still the latest releases; so are the local actionlint 1.7.12,
  zizmor 1.33.1, gitleaks 8.30.1 and trivy 0.77.0.

**Verification** on native `aarch64-apple-darwin`, with rustup's Rust 1.100.1 first on `PATH`:
- `make ci` passed: formatting, strict Clippy, the source checks (19 SQLite and 28
  desktop-asset tests on Python 3.15.3), and 150 default, 149 headless and 502 all-feature
  library tests plus the 61 desktop and the integration tests. `desktop-file-validate` was not
  installed and did not run.
- `make security` passed: gitleaks found no leak in 37 commits, trivy and `cargo audit` found no
  vulnerability, with the same three unmaintained-crate warnings (zbus_names, zvariant,
  zvariant_derive), and actionlint and zizmor found nothing.
- Windows, Linux and Intel macOS were not built here; the release workflow's `checks` job is
  their first build with this lock.

## 2026-12-22 update

A routine update: `cargo update` on the committed lock (570 → 565 entries, `cargo metadata
--locked` clean). Every direct dependency was checked against crates.io, and the toolchain,
actions and tools against their latest releases.

**Direct pins.**
- **eframe/egui** 0.38.0 → 0.38.1: fixes for wgpu screenshots, the tint of bitmap fonts and
  `round_to_decimals`, and faster text with mixed font sizes.
- **toml_edit** 0.25.21 → 0.25.22: a table header without a key no longer panics. Huda parses a
  client's `config.toml` with it.
- **tree-sitter** 0.27.2 → 0.27.3: node reuse in incremental parses. Its release notes are empty;
  this is from its commit list. Huda parses each source once.
- **tree-sitter-c-sharp** 0.24.0 → 0.25.0, the only breaking move, for the optional
  `code-adapter`:
  - Only the first branch of an `#if` is parsed; the rest, up to `#endif`, is one `preproc_else`
    token. Every declaration in an `#elif` or `#else` branch would have been missing without a
    trace. `parse_tree` therefore blanks the `#if`, `#elif`, `#else` and `#endif` lines, with the
    same byte length, so all branches are read as before. Source that only parses one branch at a
    time (two headers for one body) falls back to the first branch; it was refused before.
  - `///` is now a `documentation_comment`, which the comment lookup already accepts. It includes
    its newline, as in the Rust grammar.
  - C# 15 unions are a `union_declaration`. They are published as a struct with their members;
    before, a union was misread as a function.
  - Nodes, relations and published definitions of a sample with these constructs were compared
    between both versions: apart from the union and the newline they are the same.
- Every other direct dependency was already at its latest release; `libc` stays `0.2` while its
  1.0 is an alpha.

**Other locked packages.** Among them:
- rustls 0.23.49 offers the X25519MLKEM768 and SECP384R1 key shares in TLS 1.3, and
  aws-lc-rs 1.20.0 fixes undefined behaviour in its key schedule and wipes keys.
- tokio 1.55.0, hyper-rustls 0.27.11, cc 1.15.0, muda 0.22.3, ksni 0.3.9, libc 0.2.192 and
  pxfm 0.2.2.
- android-properties, combine, fs_extra, same-file, walkdir and winapi-util are gone, and
  windows-link 0.100.0 is new.

**Toolchain, CI and tools.**
- cosign v3.1.6 → v3.1.7 in the release workflow. Its keyless and KMS bundles have the same
  structure as those of v3.1.6. The installer's own verification runs only on GitHub.
- Rust 1.100.1, Python 3.15.3, checkout v7.0.1, setup-python v7.1.0, upload-artifact v7.0.2,
  download-artifact v8.0.2, cosign-installer v4.1.4 and Inno Setup 7.1.1 are still the latest
  releases; so are the local actionlint 1.7.12, zizmor 1.33.1, gitleaks 8.30.1 and trivy 0.77.0.

**Verification** on native `aarch64-apple-darwin`, with rustup's Rust 1.100.1 first on `PATH`:
- `make ci` passed on this lock together with the fixes committed after it: formatting, strict
  Clippy, the source checks, and 172 default, 171 headless and 527 all-feature library tests plus
  the desktop and the integration tests. `desktop-file-validate` was not installed and did not run.
- `make security` passed: gitleaks found no leak, trivy and `cargo audit` found no vulnerability,
  with the same three unmaintained-crate warnings, and actionlint and zizmor found nothing.
- The library and the helper also pass strict Clippy for `x86_64-unknown-linux-gnu` and
  `x86_64-pc-windows-msvc`. C dependencies were not compiled for them, and nothing was linked or
  run. The desktop was not checked for them. The release workflow's `checks` job is the first build
  on Windows, Linux and Intel macOS with this lock.

## 2026-12-24 release workflow for six targets

Every version was read at its source on 2026-12-24: the latest release of each action, the commit
of its tag from `git ls-remote`, and the published SHA-256 values.

- **New actions:** actions/cache v6.1.0 for crates and build output, actions/attest v4.2.2 for an
  additional GitHub attestation, and Azure/artifact-signing-action v2.0.0 for Authenticode. The
  other four pins are still the latest releases.
- **New build tools:** the static AppImage runtime type2-runtime 20251108, pinned by SHA-256 for
  both architectures in `scripts/package_desktop.py`, and Ubuntu's `mksquashfs` 4.6.1. The AppImage
  is made without appimagetool.
- **Containers:** `packaging/linux/Dockerfile` builds on Ubuntu 24.04, and
  `scripts/start_appimage.sh` starts the AppImage on Debian 13, Fedora 44 and AlmaLinux 10. They are
  pinned by digest and come from Amazon's public mirror of the official images, because Docker Hub
  limits anonymous downloads. The container's Python is the official image of `.python-version`.
- **Runners:** `ubuntu-24.04-arm` and `windows-11-arm` are new. Linux stays on 24.04, now as the
  glibc 2.39 baseline of the AppImage.
- **Newer versions that were left out:** Rust 1.101.0, Inno Setup 7.2.0 and rustup 1.29.4 exist.
  They are upgrades of their own, not part of this change.
- `.github/actions/setup`, `.github/zizmor.yml` and `scripts/smoke_binary.py` are no longer used.

**Verification** on native `aarch64-apple-darwin` and in the `linux/arm64` container, in a temporary
copy with version 1.5.0:
- `make release-check` passed in one run: `make ci` with Clippy and the Rust tests in three feature
  sets on macOS and on Linux, `make security` and `make audit`. The three unmaintained-crate warnings
  are the same as before.
- The macOS app and the Linux aarch64 AppImage were built, checked and started. The AppImage opened
  its window on Debian, Fedora and AlmaLinux.
- Not run: Windows, Intel macOS, Linux x86_64, notarization, Azure signing, Sigstore, the GitHub
  attestation and publishing. Only a run on GitHub can show those.

## 2026-12-25 languages of the desktop

The `desktop` feature gains five exact pins, each the latest release on crates.io that day. The
headless build uses none of them directly.

- **sys-locale 0.3.2** reads the system's preferred languages in order.
- **icu_locale_core, icu_plurals and icu_decimal 2.4.0** (ICU4X, Unicode-3.0 license) parse language
  tags and hold the plural rules and number formats of CLDR. Their data is compiled in.
- **unicode-bidi 0.3.18** orders mixed text. egui 0.38.1 shapes Arabic but sets it from left to right.

`Cargo.lock` gains nine packages and changes no other: sys-locale, unicode-bidi, icu_plurals,
icu_decimal, their data packages icu_plurals_data and icu_decimal_data, icu_locale_fallback,
icu_locale_fallback_data and fixed_decimal 0.7.3. icu_locale_core was already there.

The Linux desktop also carries **Noto Sans Arabic 2.012** (OFL 1.1, 845 kB), because no Linux system
promises an Arabic font. `NOTICE.md` names its SHA-256, and the AppImage ships its license.

**Verification** on native `aarch64-apple-darwin` and in the `linux/arm64` container:
- Strict Clippy with all features and the desktop's tests passed on both, and the all-feature tests on
  macOS. `make ci`, `make security` and `make audit` did not run.
- For `x86_64-pc-windows-msvc` the desktop and its tests passed strict Clippy with stand-ins for the C
  compiler. Nothing was linked or run there, and Intel macOS and Linux x86_64 were not checked.

## 2026-12-25 Rust 1.101.0

`rust-toolchain.toml` moves from 1.100.1 to 1.101.0, released on 2026-12-24, and `rust-version` from
1.100 to 1.101. The Linux build container installs it with rustup 1.29.4 (was 1.29.3), pinned by the
SHA-256 that rustup publishes for each architecture.

Release-note findings, none of which changed a line here:
- The new lint `let_underscore_drop_guard` and the new future-compatibility warnings find nothing.
- Cargo no longer passes `OUT_DIR` to a program started with `cargo run`. Huda never read it there.
- Cargo fetches Git dependencies with the `git` program. Huda has none.
- The newly stable functions, such as `Vec::try_remove` and `slice::split_once`, replace no code of
  Huda's.

**Other tools.** Python 3.15.3, the container images, the actions, cosign and the AppImage runtime are
still the latest releases. So is Inno Setup 7.1.1: 7.2.0 exists only as a preview. The section of
2026-12-24 above calls it a newer version, because `scripts/outdated.py` took the tag `is-7_2_0_0` for a
release. The script now skips previews.

**Verification** on native `aarch64-apple-darwin` and in the rebuilt `linux/arm64` container, with the
lock unchanged:
- rustfmt reformats nothing. Strict Clippy with all features and the all-feature tests passed on both:
  536 library and 99 desktop tests, and 16 integration tests on macOS and 6 on Linux.
- On macOS three tests with a limit in seconds first failed while other programs kept every core busy.
  They need less than one second of processor time, and passed with the same limits once the load fell.
- `make ci`, `make security` and `make audit` did not run. Windows, Intel macOS and Linux x86_64 were
  not built.

## 2026-12-25 dependency update

`cargo update` on the committed lock with Rust 1.101.0: 18 packages move, none is added or removed (574
entries, `cargo metadata --locked` clean). Every other direct dependency was already at its latest
release.

**Direct pins and ranges.**
- **tray-icon** 0.28.0 → 0.29.0: a click event gains `activation_token`, which only the Linux backend
  fills. A Wayland program can raise its own window with it. Huda matches the event with `..`, and eframe
  takes no such token for a window that is already open, so Huda does not use it. muda stays 0.22.3 and
  ksni 0.3.9.
- **tree-sitter-php** 0.25.2 → 0.26.0, for the optional `code-adapter`: fixes for interpolation, heredoc
  and nowdoc, and for keywords as names. It keeps the names of its public nodes and needs Rust 1.90.
- **tree-sitter-c-sharp** 0.25.0 → 0.25.1: fixes for `async` as an argument, patterns, casts, pointers
  and format clauses.
- The syntax trees of a PHP and a C# sample were compared between the versions. Every difference is a
  fix: the PHP sample had two errors and now has none, and a C# call that passes a variable named `async`
  is a call again. A named argument `async: 2` is still an error inside its call.

**Other locked packages.** clipboard-win 5.5.1, pxfm 0.2.3, siphasher 1.0.6, thiserror 2.0.24, uuid
1.30.0, zune-core 0.5.6, zune-jpeg 0.5.19, and the wasm-bindgen family, js-sys and web-sys, which no
shipped target compiles.

**Verification** with this lock and Rust 1.101.0:
- On native `aarch64-apple-darwin`: strict Clippy with all features, the all-feature tests (536 library,
  99 desktop and 16 integration) and the release build of `huda` and `huda-desktop`.
- In the `linux/arm64` container: strict Clippy with all features and the all-feature tests (536 library,
  99 desktop and 6 integration).
- For `x86_64-pc-windows-msvc`: strict Clippy with stand-ins for the C compiler. Nothing was linked or
  run there. Intel macOS and Linux x86_64 were not built.
- The tray icon was not clicked on any system. `make ci`, `make security` and `make audit` did not run, so
  the lock was not checked for advisories.

## 2026-12-27 Markdown parser for the release notes

`build.rs` needs a Markdown parser to take the notes of one release out of `CHANGELOG.md`, because a
heading inside code or a quotation must not end them. The lock gains two packages and changes no other
(576 entries).

- **pulldown-cmark** 0.13.6, the latest release, MIT, without its default features. It is a build
  dependency of the `desktop` feature and a development dependency for the tests, so the app and `huda`
  contain none of it.
- **unicase** 2.10.0 comes with it.
- serde and serde_json, already pinned, are now build dependencies of `desktop` as well.

**Verification** on native `aarch64-apple-darwin` with this lock and Rust 1.101.0:
- rustfmt, and strict Clippy with the default and with all features.
- The tests with the default features (181 library, 16 integration), without them (180 and 16) and with
  all features (536 library, 130 desktop, 16 integration).
- `cargo audit` reports the same three warnings as before and no vulnerability.
- Linux, Windows and Intel macOS were not built. `make ci`, `make security` and `make audit` did not run.

## 2027-01-01 dependency update

`cargo update` on the committed lock with Rust 1.101.0, and three exact pins moved to their latest
release. 38 packages move and two are added (578 entries, `cargo metadata --locked` clean). Every other
direct dependency, the toolchain, Python and the 13 pinned actions and tools were already at their latest
release.

**Direct pins.**
- **reqwest** 0.13.5 → 0.13.6: the blocking client returns a response that arrives before the whole
  request is sent, with fixes for retries and proxies. Huda sets no proxy and no retry. It brings
  tower-http 0.7.1.
- **serde_json** 1.0.157 → 1.0.158: fixes for map keys in `to_value`, and a parser that hit its
  recursion limit can be used again.
- **jsonc-parser** 0.34.2 → 0.35.0, which edits the JSON configuration of AI clients: a new tree with
  fixes for commas, indentation and comments. It refuses raw control characters in strings and nesting
  deeper than 512. Huda's calls compile unchanged. About 26,000 generated and 70 written files went
  through Huda's edits with both versions, and none came out worse.

**Grammars of the optional `code-adapter`.** tree-sitter-swift 0.7.4 → 0.7.8, tree-sitter-c-sharp
0.25.1 → 0.25.2 and tree-sitter-kotlin-ng 1.1.0 → 1.2.0.

**Other locked packages.** anyhow 1.0.106, async-trait 0.1.96, bitflags 2.13.4, cc 1.16.0, error-code
3.4.1, flate2 1.2.0, hyper-util 0.1.23, keyring-core 1.1.1, num_enum 0.7.7, pastey 0.2.4, proc-macro2
1.0.113, pxfm 0.2.5, ryu 1.0.24, smallvec 1.16.8, syn 3.0.15, thiserror 2.0.30, tokio 1.55.1, uuid
1.30.1, zbus 5.19.3, zvariant 5.15.3, and the wasm-bindgen family, js-sys and web-sys, which no shipped
target compiles. adler32furious 0.1.3 and sirocco 0.4.3 are optional parts of flate2 1.2.0, which no
build of Huda compiles.

**Verification** with this lock and Rust 1.101.0:
- On native `aarch64-apple-darwin`, from an emptied build folder: rustfmt, strict Clippy with all
  features, the source checks, and the tests with the default features (181 library, 16 integration),
  without them (180 and 16) and with all features (536 library, 130 desktop, 16 integration). Two parser
  tests with a limit in seconds failed at first while other programs kept every core busy, and passed
  when the load fell.
- In the `linux/arm64` container: `scripts/linux.sh check`, with the fixes that followed on the same day.
- `cargo audit` reports the same three warnings as before and no vulnerability.
- Windows, Intel macOS and Linux x86_64 were not built. `make ci`, `make security` and `make audit` did
  not run.

## 2027-01-01 Objective-C runtime binding

macOS starts no second process for an app that runs. It sends a reopen event instead, which winit 0.30
leaves to AppKit, and AppKit does not show a window that was hidden in the tray. The desktop now answers
that event itself.

- **objc2** 0.6.5, the latest release, MIT, for the desktop on macOS only. eframe, tray-icon and
  arboard already bring this version, so the lock gains no package and no build compiles anything new.

**Verification** on native `aarch64-apple-darwin`: a test sends the event to its own process, and a
debug build in a scratch app bundle showed its hidden window again when it was opened a second time. The
same build without the handler did not.

## 2027-01-01 Windows registry bindings

The desktop reads its own login entry to see whether it still starts this copy of Huda. On Windows that
is a value of the Run key, so `windows-sys` 0.101.0 gets the feature `Win32_System_Registry`, its tenth
here. It adds declarations only: no package, and the lock does not change.

**Verification:** for `x86_64-pc-windows-msvc`, strict Clippy of all targets with all features passed
with stand-ins for the C compiler. Nothing was linked or run there.
