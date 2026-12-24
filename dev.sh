#!/usr/bin/env bash
# Native Apple Silicon development, for a developer's machine only: no workflow or Makefile
# target calls this file, and it refuses to run in CI. The checks themselves live in the
# Makefile (`make lint`, `make test`), the ones `make ci` runs on this Mac; this script adds the
# pinned native toolchain and the packaging. Compatible with macOS's bundled Bash 3.2.
#
# It never commits or pushes (that is `make github-push`).
set -euo pipefail
ROOT="$(CDPATH='' cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
cd "$ROOT"
TARGET=aarch64-apple-darwin
PACKAGE=macos-aarch64 # its name in scripts/package_desktop.py and in the release files
FEATURES=desktop,rest
COMMAND="${1:-help}"
[ "$#" -eq 0 ] || shift
usage() {
  cat <<'EOF'
Huda — native macOS Apple Silicon (M1/M2/M3/M4 and later)
Usage: ./dev.sh <command>
  doctor     Check native arm64 host, Xcode CLI tools, Python, make and pinned Rust.
  setup      Validate optional .env, fetch crates from Cargo.lock and install the pre-commit hook.
  clean      Remove package and test output while keeping target/ directories.
  clean-all  Also remove every target/ in the checkout, Tauri schemas and mobile build output.
             Run ./dev.sh setup to fetch dependencies and install the hook again.
  lock       Explicitly resolve and validate a real Cargo.lock (network required).
  fmt        Format Rust sources using the pinned toolchain (edits source).
  check      Check workflows, formatting, Clippy for all features, sources (make lint).
  test       Run default, headless and desktop/REST/optional-adapter Rust tests (make test).
  build      Build release huda + huda-desktop for aarch64-apple-darwin.
  run        Run the desktop in debug mode, as Huda.app; no provider or login opt-in implied.
  bundle     Build and package an ad-hoc-signed Huda.app for local testing.
  dmg        Build Huda.app, DMG and SoluxHub package for local testing, not notarized.
  all        Check + test + build + app/DMG packaging.
  help       Show this help.
Existing package output is not overwritten; move prior dist artifacts explicitly.
No sudo, global installs, profile reset, autostart registration or model download.
EOF
}
fail() { printf 'ERROR: %s\n' "$*" >&2; exit 2; }
require_local() { [ -z "${CI:-}" ] || fail 'dev.sh is for local development; the release runs cargo directly.'; }
clean_output() {
  if [ -L "$ROOT/${BASH_SOURCE[0]##*/}" ] || [ ! -f Cargo.toml ] || [ ! -f rust-toolchain.toml ]; then
    fail 'Run cleanup using the dev.sh file in the Huda checkout.'
  fi
  local generated=( -path ./dist -o -path ./test-results -o -path ./coverage
                    -o -name __pycache__ -o -name .pytest_cache )
  local gen
  if [ "$COMMAND" = clean-all ]; then
    generated+=( -o -name target )
    for gen in ./gen ./src-tauri/gen; do
      generated+=( -o -path "$gen/schemas"
                   -o -path "$gen/android/.gradle"
                   -o -path "$gen/android/build"
                   -o -path "$gen/android/app/build"
                   -o -path "$gen/apple/build"
                   -o -path "$gen/apple/DerivedData" )
    done
  fi
  # Prune Cargo output in clean mode. Physical traversal keeps symlinked directories out of scope.
  find -P . -type d \( -name .git -prune \
    -o \( "${generated[@]}" \) -prune -exec rm -rf -- {} + \
    -o -name target -prune \)
}
case "$COMMAND" in help|-h|--help) usage; exit 0;;
  doctor|setup|clean|clean-all|lock|fmt|check|test|build|run|bundle|dmg|all) ;;
  *) usage >&2; fail "Unknown command: $COMMAND";; esac
[ "$#" -eq 0 ] || fail "Unexpected arguments; no shell-forwarded build or application options are accepted"
case "$COMMAND" in
  clean|clean-all) require_local; clean_output; exit 0;;
esac
[ "$(uname -s)" = Darwin ] || fail 'This script targets native macOS arm64, not Linux/Windows.'
[ "$(uname -m)" = arm64 ] || fail 'Use an arm64 terminal and native Rust; x86_64/Rosetta is not supported here.'
[ "$(sysctl -in sysctl.proc_translated 2>/dev/null || true)" != 1 ] || fail 'Rosetta is not a native arm64 build.'
command -v xcrun >/dev/null 2>&1 || fail 'Install Apple Command Line Tools explicitly before continuing.'
xcrun --find clang >/dev/null
xcrun --sdk macosx --show-sdk-path >/dev/null
require_local
# The Python of .python-version (the release uses it) when installed, else python3, never older
# than 3.13. make gets the same one.
PYTHON="python$(cut -d. -f1-2 .python-version)"
command -v "$PYTHON" >/dev/null 2>&1 || PYTHON=python3
command -v "$PYTHON" >/dev/null 2>&1 || fail 'Python 3.13 or newer is required (.python-version).'
"$PYTHON" -c 'import sys; assert sys.version_info >= (3,13), "Python >=3.13 required (.python-version)"'
command -v rustup >/dev/null 2>&1 || fail 'Install native rustup explicitly; this script never downloads a toolchain implicitly.'
command -v make >/dev/null 2>&1 || fail 'make is required; it runs the checks (Apple Command Line Tools ship it).'
TOOLCHAIN="$("$PYTHON" -c 'import tomllib; print(tomllib.load(open("rust-toolchain.toml","rb"))["toolchain"]["channel"])')"
# Use an explicit installed toolchain to avoid rustup shims silently installing one.
# grep reads to EOF here: `grep -q` after a pipe can SIGPIPE the producer under pipefail.
rustup toolchain list | grep -E "^${TOOLCHAIN}-aarch64-apple-darwin([[:space:]]|$)" >/dev/null ||
  fail "Install explicitly: rustup toolchain install $TOOLCHAIN --profile minimal --component rustfmt --component clippy"
export RUSTUP_TOOLCHAIN="$TOOLCHAIN-aarch64-apple-darwin"
# A Homebrew or distribution cargo earlier on PATH ignores RUSTUP_TOOLCHAIN; run the pinned
# toolchain's own binaries explicitly instead of whichever cargo/rustc happens to come first.
# Resolve cargo separately: a failing inner substitution would be masked by dirname.
TOOLCHAIN_CARGO="$(rustup which --toolchain "$RUSTUP_TOOLCHAIN" cargo)" ||
  fail "The pinned toolchain $RUSTUP_TOOLCHAIN has no cargo; reinstall it explicitly."
TOOLCHAIN_BIN="$(dirname "$TOOLCHAIN_CARGO")"
export PATH="$TOOLCHAIN_BIN:$PATH"
for component in rustfmt clippy; do
  rustup component list --toolchain "$RUSTUP_TOOLCHAIN" --installed | grep "^$component" >/dev/null ||
    fail "Install explicitly: rustup component add $component --toolchain $RUSTUP_TOOLCHAIN"
done
[ "$(rustc -vV | sed -n 's/^host: //p')" = aarch64-apple-darwin ] || fail 'The selected Rust toolchain is not native arm64.'
export MACOSX_DEPLOYMENT_TARGET=13.0
# Preserve portable M-series output; no target-cpu=native or global CFLAGS changes.
if [ "$COMMAND" = doctor ]; then
  rustc --version; cargo --version; "$PYTHON" --version
  printf 'Native arm64 prerequisites found. Lockfile: '
  if [ -f Cargo.lock ]; then echo present; else echo 'missing (run ./dev.sh lock explicitly)'; fi
  # Not needed to build; the pre-commit hook and the checks before a release need them.
  for tool in gh docker shellcheck gitleaks pre-commit trivy actionlint zizmor cargo-audit; do
    command -v "$tool" >/dev/null 2>&1 || echo "Note: $tool is missing; the hook or make release-check needs it (docs/release.md, Checks)."
  done
  branch="$(git symbolic-ref --quiet --short HEAD 2>/dev/null || echo 'detached HEAD')"
  [ "$branch" = main ] || echo "Note: on '$branch'; main is the only branch (AGENTS.md)."
  exit 0
fi
if [ "$COMMAND" = lock ]; then
  if [ -f Cargo.lock ]; then
    echo 'Existing lock preserved; validating it without updating dependencies.'
    cargo metadata --locked --format-version 1 >/dev/null
  else
    cargo generate-lockfile
    cargo metadata --locked --format-version 1 >/dev/null
    echo 'Resolved Cargo.lock. Review and retain it before claiming a reproducible release.'
  fi
  exit 0
fi
if [ "$COMMAND" = fmt ]; then cargo fmt --all; exit 0; fi
[ -f Cargo.lock ] || fail 'Cargo.lock is absent. Run ./dev.sh lock, review it, then retry.'
validate_env() {
  if [ ! -e .env ] && [ ! -L .env ]; then return 0; fi
  [ -f .env ] || fail '.env must be a readable regular file.'
  "$PYTHON" - <<'PY'
import re
import sys

assignment = re.compile(
    r"""(?:export[ \t]+)?[A-Za-z_][A-Za-z0-9_]*[ \t]*=[ \t]*"""
    r"""(?:'[^']*'|"(?:[^"\\]|\\.)*"|[^\s'"]*)(?:[ \t]+#.*)?"""
)
try:
    with open(".env", encoding="utf-8-sig") as env:
        for number, line in enumerate(env, 1):
            line = line.strip()
            if "\0" not in line and (not line or line.startswith("#") or assignment.fullmatch(line)):
                continue
            sys.exit(f"ERROR: .env line {number} must be a single KEY=VALUE assignment or a comment.")
except (OSError, UnicodeError):
    sys.exit("ERROR: .env must be readable UTF-8.")
PY
}
# The pinned toolchain is first on PATH (above), so make's cargo is the pinned one.
checks() { make --no-print-directory "$1" CARGO=cargo PYTHON="$PYTHON" CARGO_TARGET="$TARGET"; }
check() { checks lint; }
test_project() { checks test; }
build() { cargo build --locked --release --target "$TARGET" --features "$FEATURES" --bins; }
case "$COMMAND" in
  setup) validate_env; cargo fetch --locked; checks hooks;;
  check) check;;
  test) test_project;;
  build) build;;
  # The desktop starts its sibling huda helper; build both so the helper exists and is current.
  # A bare executable is named after its file on macOS and has no identifier, so the debug build
  # runs from a development Huda.app with the same name and identifier as the packaged app.
  run) cargo build --locked --target "$TARGET" --features "$FEATURES" --bins
    app="$("$PYTHON" scripts/package_desktop.py "$PACKAGE" --dev-app)"
    exec "$app/Contents/MacOS/huda-desktop";;
  bundle) build; "$PYTHON" scripts/package_desktop.py "$PACKAGE" --app;;
  dmg) build; "$PYTHON" scripts/package_desktop.py "$PACKAGE";;
  all) check; test_project; build; "$PYTHON" scripts/package_desktop.py "$PACKAGE";;
esac
