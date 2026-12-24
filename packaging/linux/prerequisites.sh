#!/bin/sh
# What building, testing and packing Huda needs on Ubuntu 24.04. The release's Linux runners and
# the local container (Dockerfile) both install exactly this list.
#
# The windowing libraries are here as libraries, not as headers: Huda opens them while it runs, and
# scripts/package_desktop.py puts a copy of each into the AppImage.
set -eu

if [ "$(id -u)" = 0 ]; then sudo=; else sudo=sudo; fi
export DEBIAN_FRONTEND=noninteractive
$sudo apt-get update -q
$sudo apt-get install -qy --no-install-recommends \
  build-essential pkg-config desktop-file-utils squashfs-tools \
  libx11-6 libx11-xcb1 libxcb1 libxcursor1 libxi6 libxrandr2 \
  libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libwayland-cursor0 libwayland-egl1
