#!/usr/bin/env bash
# Regenerate the raster icons from the SVG sources.
# Needs macOS (iconutil), python3 and resvg (cargo install resvg).
# Set RESVG if resvg is not on PATH.
set -euo pipefail

readonly RESVG="${RESVG:-resvg}"
icons_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly icons_dir
readonly master="$icons_dir/../icon.svg"
readonly small="$icons_dir/openstudio-small.svg"
# Pixel-aligned cuts for small sizes. The mac ones keep the icon grid padding;
# the full-bleed one is for Windows and favicons.
readonly ICO_SMALL_MAX=48
readonly ICNS_POINT_SIZES=(16 32 128 256 512)
readonly ICO_SIZES=(16 32 48 64 128 256)
readonly PNG_SIZES=(256 512)

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# render <source> <pixels> <output>
render() {
  "$RESVG" --width "$2" --height "$2" "$1" "$3"
}

# icns_source <pixels>
icns_source() {
  case "$1" in
    16 | 32) echo "$icons_dir/openstudio-mac-$1.svg" ;;
    *) echo "$master" ;;
  esac
}

iconset="$work/openstudio.iconset"
mkdir "$iconset"
for size in "${ICNS_POINT_SIZES[@]}"; do
  retina=$((size * 2))
  render "$(icns_source "$size")" "$size" "$iconset/icon_${size}x${size}.png"
  render "$(icns_source "$retina")" "$retina" "$iconset/icon_${size}x${size}@2x.png"
done
iconutil --convert icns --output "$icons_dir/openstudio.icns" "$iconset"

ico_pngs=()
for size in "${ICO_SIZES[@]}"; do
  source="$master"
  if ((size <= ICO_SMALL_MAX)); then source="$small"; fi
  render "$source" "$size" "$work/ico-$size.png"
  ico_pngs+=("$work/ico-$size.png")
done
python3 - "$icons_dir/openstudio.ico" "${ico_pngs[@]}" <<'PY'
"""Pack PNG files into a Windows ICO container."""
import struct
import sys

output, paths = sys.argv[1], sys.argv[2:]
images = [open(path, "rb").read() for path in paths]
offset = 6 + 16 * len(images)
directory = struct.pack("<HHH", 0, 1, len(images))
for data in images:
    width, height = struct.unpack(">II", data[16:24])
    # A size byte of 0 means 256.
    directory += struct.pack("<BBBBHHII", width % 256, height % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
with open(output, "wb") as ico:
    ico.write(directory + b"".join(images))
PY

for size in "${PNG_SIZES[@]}"; do
  render "$master" "$size" "$icons_dir/openstudio-$size.png"
done
