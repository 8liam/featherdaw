#!/bin/sh
# Creates $BEAT_LAB/.venv with everything ref.py and listen.py need. About 2 GB with the stem and speech models.
set -e
LAB="${BEAT_LAB:-$PWD/beat-lab}"
mkdir -p "$LAB/refs" "$LAB/styles"
# Newer Pythons lack ready-made builds of some audio packages (3.15 failed on "av"), so prefer 3.14 (tested), then 3.13 or 3.12.
PYBIN=""
for v in 3.14 3.13 3.12; do command -v "python$v" >/dev/null && PYBIN="python$v" && break; done
[ -n "$PYBIN" ] || { echo "Install Python 3.12, 3.13 or 3.14 first." >&2; exit 1; }
[ -d "$LAB/.venv" ] || "$PYBIN" -m venv "$LAB/.venv"
"$LAB/.venv/bin/pip" install -q -U pip 'yt-dlp[default]' imageio-ffmpeg numpy scipy matplotlib soundfile pyloudnorm mido pillow librosa faster-whisper torch torchaudio demucs
command -v ffmpeg >/dev/null || ln -sf "$("$LAB/.venv/bin/python" -c 'import imageio_ffmpeg as i; print(i.get_ffmpeg_exe())')" "$LAB/.venv/bin/ffmpeg"
echo "ready: $LAB"
