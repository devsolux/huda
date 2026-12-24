---
name: dependency-and-runtime-standards
description: Huda's permanent rules for toolchains, runtimes, dependency versions and upgrades. Covers the Rust 1.100.1 pin, edition 2024, Cargo.toml version strings and exact pins, cargo lints, Rust 1.100 idioms, the Python 3.13+ scripts and Node.js if a package.json ever appears. Use it before you edit Cargo.toml, Cargo.lock, rust-toolchain.toml, .python-version, scripts/*.py or a workflow toolchain, and before you add, upgrade or remove a dependency.
---

# Dependency and runtime standards

These rules keep Huda on current toolchains and dependencies with no legacy workarounds. They
add to [AGENTS.md](../../../AGENTS.md), which still governs. Don't claim a version, a lockfile or
a passing check you didn't observe.

## Runtime baselines

- **Rust.** [`rust-toolchain.toml`](../../../rust-toolchain.toml) pins the exact toolchain
  (`1.100.1`). `Cargo.toml` sets `edition = "2024"` and `rust-version = "1.100"`, the major and
  minor of that pin. The release workflow and `scripts/linux.sh` read the pin from that file, so
  neither names a Rust version itself.
  - When you change the pin, update these together: `rust-toolchain.toml`, `rust-version`, the
    README badge and prerequisites, `docs/dependency-versions.md`, `docs/desktop-build.md` and
    the versions in this skill.
  - `make ci` refuses a `rustc` that isn't the pinned one.
  - A Homebrew `cargo` earlier on `PATH` ignores rustup. Put
    `$(dirname "$(rustup which --toolchain 1.100.1 cargo)")` first on `PATH`, or use `./dev.sh`.
- **Python.** The scripts under `scripts/` and `examples/` use only the standard library and
  need Python 3.13 or later. [`.python-version`](../../../.python-version) names the one the
  release uses; `make` and `./dev.sh` prefer it when installed.
  - If a third-party package is ever needed, declare it in a PEP 621 `pyproject.toml` with
    `requires-python = ">=3.13"`.
  - Give such a package a range (`>=X.Y,<X+1` or `~=X.Y`), never a `==` pin.
- **Node.js.** There is no `package.json` today; skip Node work while that holds. If one is
  added:
  - Set `"engines": { "node": ">=24.0.0" }` and an `.nvmrc` of `24`.
  - Use caret ranges (`"^X.Y.Z"`).
  - Leave other operators and protocols (`workspace:`, `file:`, `git+`, `npm:`) as they are.
  - Use native Node 24 APIs (`fetch`, `fs.rm`, `fs.glob`, `--env-file`, `node:test`) instead of
    `node-fetch`, `rimraf`, `glob` or `cross-env`.
- **No shims.** Add no polyfill, compatibility layer or fallback for an older toolchain or an
  older dependency API. Migrate the code to the new API instead.

## Cargo.toml version strings

Use the rules below for `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]` and every
`[target.'cfg(…)'.…]` table:

- **Exact pins.** An `=X.Y.Z` pin is deliberate: it fixes the desktop, storage, network and
  Windows stack. Keep the `=`. When you upgrade, move the pin to the current stable release.
- **Plain requirements.** A crate at major 1 or later is written `"X"`. A `0.Y.Z` crate with
  `Y ≥ 1` is written `"0.Y"`. A `0.0.Z` crate stays the exact `"0.0.Z"`, because Cargo treats
  each of its patches as breaking.
- **Left as they are:**
  - prereleases and build metadata (`libc` stays `"0.2"` while its 1.0 is an alpha);
  - every other operator;
  - `path`, `git` and `workspace` dependencies;
  - any dependency whose inline comment says it must stay pinned.
- **Editing.** Keep inline keys (`features`, `optional`, `default-features`, `package`) and
  comments. Edit by hand or with a format-preserving tool, never by re-serializing the file.
- **Package version.** `[package] version` is the released version. A dependency or toolchain
  upgrade never changes it; only a release does.

## Lints

- **`[lints.cargo]`** keeps `unused_dependencies = "warn"`. Remove a dependency it reports;
  don't allow the lint.
- **`[lints.rust]`** denies `unsafe_op_in_unsafe_fn`.
- **`[lints.clippy]`** warns on `all`. `make lint` runs Clippy with `-D warnings` on all targets
  and all features.

## Rust 1.100 and edition 2024 idioms

- **Never type.** Write `!` for a type that has no values. Don't use `std::convert::Infallible`.
- **Let chains.** Write `if let … && …` instead of nested `if let` blocks.
- **Trimming.** Use `str::trim_prefix` / `trim_suffix` for "remove it if it is there" rather than
  `strip_prefix(p).unwrap_or(s)`.
- **Newer APIs.** Use `bool::toggle()`, `Vec::from_fn` and `core::mem::DropGuard` wherever they
  state the intent more directly than the code they replace.
- **Build directory.** Never hardcode Cargo's `target/` layout. Read the target directory from
  `cargo metadata --format-version 1 --no-deps` (`target_directory`), as
  `scripts/package_desktop.py` does in `target_directory()`. Below that directory, use only
  Cargo's documented `<triple>/<profile>/` artifact path.

## Upgrade workflow

1. **Start clean.**
   - Run `cargo clean`.
   - Delete `Cargo.lock` only for a full re-resolution. It is committed, so a routine update is
     `cargo update`.
2. **Check what is current.** Ask the registry (`cargo info <crate>`, `cargo search`); never
   guess a version. Upgrade to the latest stable release that the pinned Rust supports.
3. **Read the release notes.** Do this for every crate that crosses a breaking version
   (`0.Y` → `0.Y+1`, `X` → `X+1`). Migrate the calling code directly and note behaviour changes
   such as defaults, parsing and visuals.
4. **Regenerate and inspect the lock.**
   - Run `cargo generate-lockfile` or `cargo update`.
   - Run `cargo metadata --format-version 1 --locked > /dev/null`.
   - Review the `Cargo.lock` diff.
5. **Verify.** An upgrade touches the whole project, so its own checks are:
   - `make lint` and `make test`: formatting, strict Clippy, the source checks and the tests in
     three feature sets.
   - `cargo audit`, for the advisories of the new lock.
   - `scripts/linux.sh check`, when a crate changed that has code of its own for Linux.
   - Not `make ci`, `make security`, `make audit` or `make release-check`: those run only when the
     owner asks for a release or names one of them (`AGENTS.md`, Checks and releases).
   - The Mac and its Linux container are the only local evidence. Windows and Intel macOS are
     checked only by the release workflow's `build` job. Say that; don't claim those targets.
6. **Record it.**
   - In `CHANGELOG.md` under Unreleased: Changed for upgrades, Security for advisories.
   - In `docs/dependency-versions.md`: update the table, and add a dated section saying what
     changed, what was run and on which machine.
   - Update the versions in the README and `docs/desktop-build.md`.
   - Update the exact-pin assertions in `scripts/test_desktop_assets.py`.
7. **Commit.** Make one commit per logical change: the toolchain, the dependency upgrade and its
   migration, and each security fix (`fix(deps): …`). Commit and push only when asked.
