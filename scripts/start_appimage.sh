#!/usr/bin/env bash
# Starts a finished AppImage on other distributions than the one that built it, and waits for its
# window. Needs Docker and an AppImage of this computer's own architecture.
#
#   scripts/start_appimage.sh dist/linux-aarch64/Huda-<version>-linux-aarch64.AppImage
#
# Each distribution gets only its graphics drivers, which every desktop has. All other libraries
# have to come with the file. The display is a virtual one in a container of its own, so nothing it
# needs is installed beside the AppImage.
set -euo pipefail

[ $# = 1 ] && [ -f "$1" ] || { sed -n '2,6s/^# \{0,1\}//p' "$0"; exit 2; }
command -v docker >/dev/null 2>&1 || { echo "error: Docker is required"; exit 1; }
FILE="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"
REGISTRY=public.ecr.aws/docker/library
DEBIAN="$REGISTRY/debian:13@sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c"
FEDORA="$REGISTRY/fedora:44@sha256:15da97ed9aa94dd3d92c3925eb89520f6c80e07ea7ee24cba848d1f8b6912b3e"
ALMALINUX="$REGISTRY/almalinux:10@sha256:ccf217024b3d5e268cc208d1edb384a1edee6359370cf6ea1ecbc42254e57375"
NAME="huda-appimage-$$"

cleanup() {
  docker rm --force "$NAME-display" "$NAME-app" >/dev/null 2>&1 || true
  docker volume rm "$NAME" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# The packages first, in images of their own, so that the time limits below are only for the start.
image() { printf 'FROM %s\nRUN %s\n' "$2" "$3" | docker build --quiet --tag "huda-start-$1" - >/dev/null; }
APT='apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -qy --no-install-recommends'
DNF='dnf install -qy mesa-libEGL mesa-libGL mesa-dri-drivers'
image display "$DEBIAN" "$APT xvfb x11-utils"
image debian "$DEBIAN" "$APT libegl1 libgl1 libgl1-mesa-dri"
image fedora "$FEDORA" "$DNF"
image almalinux "$ALMALINUX" "$DNF"

running() { [ "$(docker inspect --format '{{.State.Running}}' "$1")" = true ]; }
windows() { docker exec "$NAME-display" xwininfo -display :77 -root -tree 2>/dev/null; }
# Waits up to four minutes until a command succeeds, as long as the container runs.
wait_for() {
  local container="$1" started=$SECONDS
  shift
  until "$@"; do
    if ! running "$container" || [ $((SECONDS - started)) -gt 240 ]; then
      docker logs --tail 40 "$container"
      return 1
    fi
    sleep 1
  done
}
# The window's class is the app ID, so that it belongs to the menu entry <app ID>.desktop. egui
# leaves the instance, which xwininfo prints before the class, empty.
has_window() { grep -q ' "com.devsolux.huda")' <<< "$(windows)"; }

docker volume create "$NAME" >/dev/null
docker run --detach --name "$NAME-display" --network none --ipc shareable -v "$NAME:/tmp/.X11-unix" \
  huda-start-display Xvfb :77 -screen 0 1280x800x24 -ac -nolisten tcp >/dev/null
wait_for "$NAME-display" windows >/dev/null || { echo "::error::The virtual display did not start"; exit 1; }

for DISTRIBUTION in debian fedora almalinux; do
  docker run --detach --name "$NAME-app" --network none --ipc "container:$NAME-display" -e DISPLAY=:77 \
    -v "$NAME:/tmp/.X11-unix" -v "$FILE:/Huda.AppImage:ro" "huda-start-$DISTRIBUTION" sh -euc '
    export HOME=/tmp/home
    mkdir -m 700 "$HOME"
    install -m 755 /Huda.AppImage /tmp/Huda.AppImage
    # Containers have no FUSE.
    exec /tmp/Huda.AppImage --appimage-extract-and-run' >/dev/null
  if ! wait_for "$NAME-app" has_window; then
    echo "::error::Huda did not open its window on $DISTRIBUTION. The display shows:"
    windows || true
    exit 1
  fi
  # It has to stay open, not only appear.
  sleep 5
  if ! running "$NAME-app"; then
    echo "::error::Huda ended by itself on $DISTRIBUTION"
    docker logs --tail 40 "$NAME-app"
    exit 1
  fi
  echo "started with its window: $DISTRIBUTION"
  docker rm --force "$NAME-app" >/dev/null
done
