#!/usr/bin/env bash
set -euo pipefail

platform=${1:?platform required}
version=${2:?version required}
binary=${3:?path to the built FeatherDAW executable required}
output=${4:?output directory required}
project=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
icons="$project/assets/icons"
packs="$project/assets/packs"
presets="$project/assets/presets"
demo="$project/assets/demo"
name="featherdaw-$version-$platform"
stage=$(mktemp -d "${TMPDIR:-/tmp}/featherdaw-package.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
mkdir -p -- "$output"

case "$platform" in
    macos-arm64)
        bundle="$stage/FeatherDAW.app"
        mkdir -p -- "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
        install -m 755 -- "$binary" "$bundle/Contents/MacOS/featherdaw"
        cp -R -- "$packs" "$bundle/Contents/Resources/packs"
        cp -R -- "$presets" "$bundle/Contents/Resources/presets"
        cp -R -- "$demo" "$bundle/Contents/Resources/demo"
        plist="$bundle/Contents/Info.plist"
        cp -- "$project/packaging/macos/Info.plist" "$plist"
        plutil -insert CFBundleShortVersionString -string "${version%%-*}" "$plist"
        plutil -insert CFBundleVersion -string "${version%%-*}" "$plist"
        if [[ -f "$icons/featherdaw.icns" ]]; then
            install -m 644 -- "$icons/featherdaw.icns" "$bundle/Contents/Resources/featherdaw.icns"
            plutil -insert CFBundleIconFile -string featherdaw.icns "$plist"
        fi
        plutil -lint "$plist"
        codesign --force --sign - "$bundle"
        codesign --verify --strict "$bundle"
        archive="$name.zip"
        ditto -c -k --sequesterRsrc --keepParent "$bundle" "$output/$archive"
        (cd -- "$output" && shasum -a 256 "$archive" > "$archive.sha256")
        ;;
    linux-x64)
        root="$stage/$name"
        mkdir -p -- "$root/bin" "$root/share/applications" "$root/share/featherdaw"
        install -m 755 -- "$binary" "$root/bin/featherdaw"
        cp -R -- "$packs" "$root/share/featherdaw/packs"
        cp -R -- "$presets" "$root/share/featherdaw/presets"
        cp -R -- "$demo" "$root/share/featherdaw/demo"
        install -m 644 -- "$project/packaging/linux/featherdaw.desktop" \
            "$root/share/applications/featherdaw.desktop"
        for size in 256 512; do
            icon="$icons/featherdaw-$size.png"
            if [[ -f "$icon" ]]; then
                icon_dir="$root/share/icons/hicolor/${size}x${size}/apps"
                mkdir -p -- "$icon_dir"
                install -m 644 -- "$icon" "$icon_dir/featherdaw.png"
            fi
        done
        archive="$name.tar.gz"
        tar -czf "$output/$archive" -C "$stage" "$name"
        (cd -- "$output" && sha256sum "$archive" > "$archive.sha256")
        ;;
    *)
        printf 'Unsupported package platform %s\n' "$platform" >&2
        exit 1
        ;;
esac
