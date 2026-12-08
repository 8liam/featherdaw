#!/usr/bin/env bash
set -euo pipefail

# Ubuntu 24.04 build dependencies for cpal and GPUI's X11 and Wayland backends.
apt-get update
apt-get install -y --no-install-recommends \
    build-essential pkg-config \
    libasound2-dev libfontconfig1-dev libfreetype-dev \
    libwayland-dev libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev
