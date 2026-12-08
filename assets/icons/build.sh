#!/usr/bin/env bash
# Regenerate the raster icons from the two SVG sources.
# Needs macOS (iconutil), python3 and resvg (cargo install resvg).
# Set RESVG if resvg is not on PATH.
set -euo pipefail

readonly RESVG="${RESVG:-resvg}"
icons_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly icons_dir
readonly master="$icons_dir/../icon.svg"
readonly small="$icons_dir/openstudio-small.svg"
# Pixel sizes up to this use the small cut, which stays sharp without padding.
readonly ICNS_SMALL_MAX=32
readonly ICO_SMALL_MAX=48
readonly ICNS_POINT_SIZES=(16 32 128 256 512)
readonly ICO_SIZES=(16 32 48 64 128 256)
readonly PNG_SIZES=(256 512)

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# render <pixels> <largest size that uses the small cut> <output>
render() {
  local source="$master"
  if (($1 <= $2)); then source="$small"; fi
  "$RESVG" --width "$1" --height "$1" "$source" "$3"
}

iconset="$work/openstudio.iconset"
mkdir "$iconset"
for size in "${ICNS_POINT_SIZES[@]}"; do
  render "$size" "$ICNS_SMALL_MAX" "$iconset/icon_${size}x${size}.png"
  render "$((size * 2))" "$ICNS_SMALL_MAX" "$iconset/icon_${size}x${size}@2x.png"
done
iconutil --convert icns --output "$icons_dir/openstudio.icns" "$iconset"

ico_pngs=()
for size in "${ICO_SIZES[@]}"; do
  render "$size" "$ICO_SMALL_MAX" "$work/ico-$size.png"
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
  "$RESVG" --width "$size" --height "$size" "$master" "$icons_dir/openstudio-$size.png"
done
