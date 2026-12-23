"""Ears for agents. Usage: .venv/bin/python listen.py file.wav [out_prefix] [--bpm 155]
Prints per-8-bar loudness, band balance, punch (crest) and stereo width; writes
<out_prefix>_spec.png (full mel-ish spectrogram) and <out_prefix>_zoom.png (2 bars of the busiest
section: waveform + spectrogram, to see kick/808/clap/hat transients)."""
import sys, numpy as np, soundfile as sf, pyloudnorm as pyln
import matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
from scipy.signal import stft, butter, sosfilt

path = sys.argv[1]
pref = sys.argv[2] if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else path.rsplit(".", 1)[0]
bpm = float(sys.argv[sys.argv.index("--bpm") + 1]) if "--bpm" in sys.argv else 155.0
x, sr = sf.read(path, always_2d=True)
mono = x.mean(1)
meter = pyln.Meter(sr)
print(f"file {path}: {len(x)/sr:.1f}s sr {sr} LUFS {meter.integrated_loudness(x):.2f} peak {20*np.log10(np.abs(x).max()+1e-12):.2f} dBFS")
BANDS = [("sub 20-60", 20, 60), ("808 60-120", 60, 120), ("lowmid 120-400", 120, 400), ("mid 400-2k", 400, 2000),
         ("presence 2k-6k", 2000, 6000), ("air 6k-16k", 6000, 16000)]
def band(sig, lo, hi):
    sos = butter(4, [lo, min(hi, sr / 2 - 100)], btype="band", fs=sr, output="sos")
    return sosfilt(sos, sig)
seg = int(sr * 60 / bpm * 4 * 8)
print("per 8 bars: LUFS | band RMS dB (rel. to segment) | crest dB (punch) | side/mid dB")
print("   t(s)  LUFS  " + " ".join(f"{b[0].split()[0]:>8}" for b in BANDS) + "   crest  width")
for i in range(0, len(x) - sr, seg):
    s = x[i:i + seg]; m = s.mean(1)
    if len(s) < sr: break
    l = meter.integrated_loudness(s) if len(s) > sr * 0.5 else float("nan")
    tot = np.sqrt(np.mean(m ** 2)) + 1e-12
    bands = [20 * np.log10(np.sqrt(np.mean(band(m, lo, hi) ** 2)) / tot + 1e-12) for _, lo, hi in BANDS]
    crest = 20 * np.log10(np.abs(m).max() / tot + 1e-12)
    mid, side = (s[:, 0] + s[:, 1]) / 2, (s[:, 0] - s[:, 1]) / 2
    width = 20 * np.log10((np.sqrt(np.mean(side ** 2)) + 1e-12) / (np.sqrt(np.mean(mid ** 2)) + 1e-12))
    print(f"{i/sr:7.1f} {l:6.1f}  " + " ".join(f"{b:8.1f}" for b in bands) + f"  {crest:6.1f} {width:6.1f}")
f, t, Z = stft(mono, sr, nperseg=4096, noverlap=3072)
S = 20 * np.log10(np.abs(Z) + 1e-9)
plt.figure(figsize=(16, 6)); plt.pcolormesh(t, f, S, vmin=S.max() - 90, vmax=S.max(), shading="auto", cmap="magma")
plt.yscale("symlog", linthresh=200); plt.ylim(20, 16000); plt.xlabel("s"); plt.ylabel("Hz"); plt.title(path)
plt.savefig(pref + "_spec.png", dpi=80, bbox_inches="tight"); plt.close()
# zoom: 2 bars from the loudest 8-bar segment
energies = [np.mean(mono[i:i + seg] ** 2) for i in range(0, len(mono) - seg, seg)] or [0]
start = int(np.argmax(energies)) * seg; zl = int(sr * 60 / bpm * 8)
z = mono[start:start + zl]
fig, ax = plt.subplots(3, 1, figsize=(16, 9), sharex=True)
tt = np.arange(len(z)) / sr
ax[0].plot(tt, z, lw=0.4); ax[0].set_title(f"waveform 2 bars @ {start/sr:.1f}s (beat grid lines)")
ax[1].plot(tt, band(z, 30, 150), lw=0.4, color="r"); ax[1].set_title("30-150 Hz (kick+808)")
ax[2].plot(tt, band(z, 2000, 12000), lw=0.4, color="g"); ax[2].set_title("2k-12k (clap/hats)")
for a in ax:
    for k in range(9): a.axvline(k * 60 / bpm, color="k", lw=0.5, alpha=0.4)
plt.savefig(pref + "_zoom.png", dpi=80, bbox_inches="tight"); plt.close()
print("wrote", pref + "_spec.png", pref + "_zoom.png")
