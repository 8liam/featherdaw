#!/bin/sh
# Install FeatherDAW on macOS (Apple Silicon) or Linux (x86_64).
#
#   curl -fsSL https://raw.githubusercontent.com/8liam/featherdaw/main/install.sh | sh
#
# Environment:
#   FEATHERDAW_VERSION      Release to install, e.g. 0.1.0-alpha.8. Defaults to the newest.
#   FEATHERDAW_INSTALL_DIR  macOS: folder for FeatherDAW.app (default ~/Applications).
#                           Linux: prefix for bin/ and share/ (default ~/.local).
# FeatherDAW was called openstudio up to 0.1.0-alpha.7.
set -eu

REPO="8liam/featherdaw"
API="https://api.github.com/repos/$REPO/releases?per_page=30"

say() { printf '%s\n' "$*"; }
fail() { printf 'FeatherDAW install: %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || fail "needs '$1' on PATH"; }

note_old_install() {
    if [ -e "$1" ]; then
        say "The old openstudio is still at $1. FeatherDAW copies its settings on first launch; after that you can delete it."
    fi
}

need curl
need uname
need mktemp

os=$(uname -s)
arch=$(uname -m)
case "$os/$arch" in
    Darwin/arm64) platform=macos-arm64; ext=zip ;;
    Darwin/x86_64)
        # Rosetta shells report x86_64 on Apple Silicon.
        if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = 1 ]; then
            platform=macos-arm64; ext=zip
        else
            fail "Intel Macs have no build yet. Build from source: https://github.com/$REPO/blob/main/docs/development.md"
        fi
        ;;
    Linux/x86_64 | Linux/amd64) platform=linux-x64; ext=tar.gz ;;
    *) fail "no build for $os $arch. Builds exist for macOS Apple Silicon, Linux x86_64 and Windows x64." ;;
esac

if [ -n "${FEATHERDAW_VERSION:-}" ]; then
    version=${FEATHERDAW_VERSION#v}
    url="https://github.com/$REPO/releases/download/v$version/featherdaw-$version-$platform.$ext"
else
    # Releases are listed newest first. Take the newest one that has this platform,
    # prereleases included.
    url=$(curl -fsSL -H "Accept: application/vnd.github+json" "$API" |
        grep -o "\"browser_download_url\": *\"[^\"]*/featherdaw-[^\"]*-$platform\\.$ext\"" |
        head -n 1 |
        sed 's/.*"\(https:[^"]*\)"$/\1/') || true
    [ -n "$url" ] || fail "could not find a $platform release at https://github.com/$REPO/releases"
fi
archive=${url##*/}
version=${archive#featherdaw-}
version=${version%-"$platform"."$ext"}

tmp=$(mktemp -d "${TMPDIR:-/tmp}/featherdaw-install.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT INT TERM

say "Downloading FeatherDAW $version for $platform"
curl -fL --progress-bar -o "$tmp/$archive" "$url" || fail "download failed: $url"
curl -fsSL -o "$tmp/$archive.sha256" "$url.sha256" || fail "checksum download failed: $url.sha256"

expected=$(cut -d ' ' -f 1 <"$tmp/$archive.sha256")
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$tmp/$archive" | cut -d ' ' -f 1)
else
    actual=$(shasum -a 256 "$tmp/$archive" | cut -d ' ' -f 1)
fi
[ "$expected" = "$actual" ] || fail "checksum mismatch for $archive"
say "Checksum verified"

case "$platform" in
    macos-arm64)
        dest=${FEATHERDAW_INSTALL_DIR:-"$HOME/Applications"}
        mkdir -p -- "$dest"
        ditto -x -k "$tmp/$archive" "$tmp/unpacked"
        [ -d "$tmp/unpacked/FeatherDAW.app" ] || fail "archive has no FeatherDAW.app"
        rm -rf -- "$dest/FeatherDAW.app"
        mv -- "$tmp/unpacked/FeatherDAW.app" "$dest/FeatherDAW.app"
        say "Installed $dest/FeatherDAW.app"
        note_old_install "$dest/openstudio.app"
        say "Open it from Launchpad, Spotlight or: open \"$dest/FeatherDAW.app\""
        ;;
    linux-x64)
        need tar
        prefix=${FEATHERDAW_INSTALL_DIR:-"$HOME/.local"}
        tar -xzf "$tmp/$archive" -C "$tmp"
        root="$tmp/featherdaw-$version-$platform"
        [ -x "$root/bin/featherdaw" ] || fail "archive has no bin/featherdaw"
        mkdir -p -- "$prefix/bin" "$prefix/share"
        rm -rf -- "$prefix/share/featherdaw"
        cp -R -- "$root/share/." "$prefix/share/"
        cp -- "$root/bin/featherdaw" "$prefix/bin/featherdaw"
        chmod 755 "$prefix/bin/featherdaw"
        # Launchers do not always see ~/.local/bin on PATH, so point at the binary.
        desktop="$prefix/share/applications/featherdaw.desktop"
        if [ -f "$desktop" ]; then
            sed "s|^Exec=featherdaw|Exec=$prefix/bin/featherdaw|" "$desktop" >"$tmp/featherdaw.desktop"
            mv -- "$tmp/featherdaw.desktop" "$desktop"
        fi
        if command -v update-desktop-database >/dev/null 2>&1; then
            update-desktop-database "$prefix/share/applications" >/dev/null 2>&1 || true
        fi
        say "Installed $prefix/bin/featherdaw"
        note_old_install "$prefix/bin/openstudio"
        case ":$PATH:" in
            *":$prefix/bin:"*) say "Run it with: featherdaw" ;;
            *) say "Add $prefix/bin to your PATH, or run: $prefix/bin/featherdaw" ;;
        esac
        ;;
esac
