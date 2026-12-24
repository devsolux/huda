#!/usr/bin/env bash
# Huda on Linux, on a Mac: in a container of the computer's own architecture (linux/arm64 on
# Apple Silicon), without emulation. The release builds on GitHub's own Ubuntu 24.04 runners
# instead, with the same list of packages (packaging/linux/prerequisites.sh).
#
#   scripts/linux.sh check     Clippy, the tests in three feature sets and the source checks
#   scripts/linux.sh package   the AppImage, in dist/linux-<arch>, checked
#
# The source is read-only in the container. The build output and the crates stay in the Docker
# volumes huda-linux-target and huda-linux-cargo, so the next run is faster. HUDA_LINUX_VOLUMES
# names others, for code that must not touch them (docs/release.md, Code from other people).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
command -v docker >/dev/null 2>&1 || { echo "error: docker is required"; exit 1; }
docker info >/dev/null 2>&1 || { echo "error: Docker is not running"; exit 1; }

RUST="$(sed -n 's/^channel[[:space:]]*=[[:space:]]*"\(.*\)"[[:space:]]*$/\1/p' rust-toolchain.toml)"
ARCH="$(docker version --format '{{.Server.Arch}}')"
case "$ARCH" in arm64) ARCH=aarch64 ;; amd64) ARCH=x86_64 ;; esac
TRIPLE="$ARCH-unknown-linux-gnu"
VOLUMES="${HUDA_LINUX_VOLUMES:-huda-linux}"

run() {
  docker run --rm --init "${MOUNTS[@]}" -e TRIPLE="$TRIPLE" -v "$VOLUMES-target:/target" \
    -v "$VOLUMES-cargo:/home/builder/.cargo/registry" "$@"
}
docker build --quiet --tag huda-linux --build-arg "RUST_VERSION=$RUST" \
  --build-arg "PYTHON_VERSION=$(cat .python-version)" packaging/linux >/dev/null
MOUNTS=(-v "$PWD:/src:ro")
run huda-linux cargo fetch --locked

case "${1:-}" in
  check)
    # Without a network: a test never needs one.
    run --network none huda-linux sh -euxc '
      cargo clippy --locked --target "$TRIPLE" --all-targets --all-features -- -D warnings
      cargo test --locked --target "$TRIPLE"
      cargo test --locked --target "$TRIPLE" --no-default-features
      cargo test --locked --target "$TRIPLE" --all-features
      python3 scripts/check_sqlite.py
      python3 scripts/test_desktop_assets.py
      python3 scripts/test_release.py
      desktop-file-validate packaging/linux/com.devsolux.huda.desktop' ;;
  package)
    mkdir -p "dist/linux-$ARCH"
    MOUNTS+=(-v "$PWD/dist/linux-$ARCH:/src/dist/linux-$ARCH")
    # The files belong to the Mac's user, whom only root in the container can write as.
    run huda-linux cargo build --locked --release --target "$TRIPLE" --features desktop,rest --bins
    run --user root -e HOME=/home/builder huda-linux python3 scripts/package_desktop.py "linux-$ARCH"
    run --network none huda-linux python3 scripts/check_package.py "linux-$ARCH" --signing none ;;
  *) sed -n '2,13s/^# \{0,1\}//p' "$0"; exit 2 ;;
esac
