"""Study a beat tutorial or a finished beat: download, transcript, frames, stems, drum grids, 808, harmony, mix.
Run: $BEAT_LAB/.venv/bin/python ref.py <cmd> ...   (setup.sh creates the environment; BEAT_LAB defaults to ./beat-lab)
  fetch NAME URL                  refs/NAME/video.mp4 + video.info.json (yt-dlp, no login)
  prep  NAME                      audio.wav (44.1k stereo) + transcript.txt (timestamped speech)
  map   NAME                      2 s timeline: loudness, sub, highs, speech -> where the finished beat plays
  frames NAME START END [N] [PFX] N frames (full size png) between START and END seconds
  sheet NAME [EVERY]              contact sheets (one frame every EVERY s, timestamps) to pick frames from
  clip  NAME START END TAG        cut clips/TAG.wav and split it with demucs into clips/TAG/{drums,bass,other,vocals}.wav
  tempo FILE [LO HI]              tempo candidates and bar phase
  grid  FILE BPM T0 [BARS] [DIV]  onset grids per band, one char per step (DIV steps per bar, default 16)
  bass  FILE BPM T0 [BARS]        808 pitch per step (YIN, 25-200 Hz), glides show as changing notes
  chroma FILE BPM T0 [BARS]       pitch classes per half bar + key guess
  mel   FILE BPM T0 [BARS]        strongest melodic peaks per step (MIDI names), for contour and rhythm only
  mix   FILE [BPM]                LUFS, peak, crest, width, six-band balance
FILE may be a path. Times are seconds. T0 is the time of a downbeat."""
import sys, os, json, shutil, subprocess, numpy as np, soundfile as sf
ROOT = os.path.abspath(os.environ.get("BEAT_LAB", "beat-lab")); FF = shutil.which("ffmpeg") or ROOT + "/.venv/bin/ffmpeg"
NN = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
def name(m): m = int(round(m)); return f"{NN[m % 12]}{m // 12 - 1}"
def d(n): return f"{ROOT}/refs/{n}"
def ff(*a): subprocess.run([FF, "-v", "error", "-y", *map(str, a)], check=True)
def load(p, mono=True):
    x, sr = sf.read(p, always_2d=True); return (x.mean(1) if mono else x), sr
def bp(x, sr, lo, hi):
    from scipy.signal import butter, sosfiltfilt
    if lo <= 0: s = butter(4, hi, "low", fs=sr, output="sos")
    elif hi >= sr / 2 - 200: s = butter(4, lo, "high", fs=sr, output="sos")
    else: s = butter(4, [lo, hi], "band", fs=sr, output="sos")
    return sosfiltfilt(s, x)
def db(v): return 20 * np.log10(v + 1e-9)
def fetch(n, url):
    import yt_dlp
    os.makedirs(d(n), exist_ok=True)
    o = dict(format="bv*[height<=1080][ext=mp4]+ba[ext=m4a]/b[height<=1080]", merge_output_format="mp4", writeinfojson=True, noplaylist=True,
             outtmpl=d(n) + "/video.%(ext)s", ffmpeg_location=FF, sleep_interval_requests=1, noprogress=True, js_runtimes={"node": {}, "deno": {}})
    with yt_dlp.YoutubeDL(o) as y: y.download([url])
def prep(n):
    ff("-i", d(n) + "/video.mp4", "-vn", "-ac", 2, "-ar", 44100, d(n) + "/audio.wav")
    from faster_whisper import WhisperModel
    w = WhisperModel("small.en", compute_type="int8", cpu_threads=4)
    from scipy.signal import resample_poly
    x, _ = load(d(n) + "/audio.wav"); segs, _ = w.transcribe(resample_poly(x, 160, 441).astype("float32"), vad_filter=True)
    with open(d(n) + "/transcript.txt", "w") as f:
        for s in segs: f.write(f"[{s.start:7.1f}-{s.end:7.1f}] {s.text.strip()}\n")
    print(open(d(n) + "/transcript.txt").read()[:200])
def speech(n):
    out = []
    p = d(n) + "/transcript.txt"
    if os.path.exists(p):
        for l in open(p):
            a, b = l[1:l.index("]")].split("-"); out.append((float(a), float(b)))
    return out
def cmap(n):
    x, sr = load(d(n) + "/audio.wav"); sp = speech(n)
    lo, hi = bp(x, sr, 0, 120), bp(x, sr, 5000, 16000); w = 2 * sr
    print("  t   rms   sub  high speech")
    for i in range(0, len(x) - w, w):
        t = i / sr; s = any(a < t + 2 and b > t for a, b in sp)
        r = [db(np.sqrt(np.mean(v[i:i + w] ** 2))) for v in (x, lo, hi)]
        print(f"{t:5.0f} {r[0]:5.0f} {r[1]:5.0f} {r[2]:5.0f} {'S' if s else '.'} " + "#" * max(0, int(r[0] + 50) // 2))
def frames(n, a, b, N=12, pfx="f"):
    a, b, N = float(a), float(b), int(N); os.makedirs(d(n) + "/frames", exist_ok=True)
    for t in np.linspace(a, b, N):
        ff("-ss", f"{t:.2f}", "-i", d(n) + "/video.mp4", "-frames:v", 1, f"{d(n)}/frames/{pfx}_{t:07.2f}.png")
    print("\n".join(sorted(f"{d(n)}/frames/{f}" for f in os.listdir(d(n) + "/frames") if f.startswith(pfx + "_"))))
def sheet(n, every=5):
    from PIL import Image, ImageDraw
    import tempfile, glob
    every = float(every)
    with tempfile.TemporaryDirectory() as T:
        ff(*(("-hwaccel", "videotoolbox") if sys.platform == "darwin" else ()), "-i", d(n) + "/video.mp4", "-vf", f"fps=1/{every},scale=480:-2", T + "/%05d.png")
        fs = sorted(glob.glob(T + "/*.png")); ims = [Image.open(f).convert("RGB") for f in fs]
        w, h = ims[0].size; per = 20
        for k in range(0, len(ims), per):
            S = Image.new("RGB", (w * 4, h * 5))
            for j, im in enumerate(ims[k:k + per]):
                ImageDraw.Draw(im).text((6, 4), f"{(k + j + .5) * every:.0f}s", fill=(255, 40, 40), font_size=30)
                S.paste(im, ((j % 4) * w, (j // 4) * h))
            p = f"{d(n)}/sheet_{k // per:02d}.jpg"; S.save(p, quality=80); print(p)
def clip(n, a, b, tag):
    c = f"{d(n)}/clips"; os.makedirs(c, exist_ok=True); w = f"{c}/{tag}.wav"
    ff("-ss", a, "-to", b, "-i", d(n) + "/audio.wav", w)
    subprocess.run([sys.executable, "-m", "demucs", "-n", "htdemucs", "-d", ("mps" if sys.platform == "darwin" else "cpu"), "-o", c, "--filename", "{track}/{stem}.{ext}", w], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if os.path.isdir(f"{c}/htdemucs/{tag}"): os.rename(f"{c}/htdemucs/{tag}", f"{c}/{tag}")
    print(w, os.listdir(f"{c}/{tag}"))
def env(x, sr, lo, hi, hop=220):
    from scipy.signal import stft
    f, t, Z = stft(x, sr, nperseg=1024, noverlap=1024 - hop, boundary=None, padded=False)
    M = np.log1p(200 * np.abs(Z[(f >= lo) & (f < hi)]) / (np.abs(Z).max() + 1e-9))
    o = np.maximum(0, np.diff(M, axis=1, prepend=M[:, :1])).mean(0); return o, sr / hop
def tempo(p, lo=60, hi=200):
    x, sr = load(p); o, r = env(x, sr, 30, 16000); o = o - o.mean(); lo, hi = float(lo), float(hi)
    ac = np.correlate(o, o, "full")[len(o) - 1:]; ac /= ac[0]; res = []
    for b in np.arange(lo, hi, .1):
        s = 0
        for k, w in ((1, .5), (2, 1), (4, 1.5), (8, 1.5)):
            L = 60 / b * r * k
            if L < len(ac) - 2: s += w * np.interp(L, np.arange(len(ac)), ac)
        res.append((s, b))
    res.sort(reverse=True); out = []
    for s, b in res:
        if all(abs(b - c) > 1.5 for _, c in out): out.append((s, b))
        if len(out) == 6: break
    print("bpm candidates:", ", ".join(f"{b:.1f} ({s:.2f})" for s, b in out))
    ol, r2 = env(x, sr, 30, 120)
    for s, b in out[:3]:
        L = 60 / b * 4 * r2; best = max(np.linspace(0, L, 128, endpoint=False), key=lambda ph: sum(ol[int(i)] for i in np.arange(ph, len(ol) - 1, L)))
        print(f"  {b:.1f}: low-end bar phase t0 ~ {best / r2:.3f} s (check against grid)")
BANDS = [("low 30-110", 30, 110), ("kick-click 110-400", 110, 400), ("snare 400-3k", 400, 3000), ("clap 1.5k-5k", 1500, 5000), ("hat 7k-16k", 7000, 16000)]
def grid(p, bpm, t0, bars=8, div=16):
    x, sr = load(p); bpm, t0, bars, div = float(bpm), float(t0), int(bars), int(div); sl = 240 / bpm / div
    print(f"step {sl * 1000:.1f} ms; X strong, x medium, . weak/none; offset = mean ms late of strong hits")
    for nm, lo, hi in BANDS:
        o, r = env(x, sr, lo, hi); th = np.percentile(o, 98); print(nm); offs = []
        for b in range(bars):
            row = ""
            for s in range(div):
                c = (t0 + (b * div + s) * sl) * r; a, e = int(max(0, c - .4 * sl * r)), int(c + .55 * sl * r)
                if e > len(o) or e <= a: row += " "; continue
                w = o[a:e]; v = w.max() / th
                row += "X" if v > .8 else "x" if v > .42 else "."
                if v > .8: offs.append((a + w.argmax() - c) / r * 1000)
                if s % 4 == 3 and s < div - 1: row += "|"
            print(f"  {b + 1:2d} {row}")
        if offs: print(f"  offset {np.mean(offs):+.0f} ms, spread {np.std(offs):.0f} ms")
def bass(p, bpm, t0, bars=8):
    import librosa
    x, sr = load(p); x = librosa.resample(bp(x, sr, 22, 260), orig_sr=sr, target_sr=4000); sr = 4000; hop = 40
    f = librosa.yin(x, fmin=25, fmax=220, sr=sr, frame_length=640, hop_length=hop, trough_threshold=.15)
    rms = librosa.feature.rms(y=x, frame_length=400, hop_length=hop)[0]; g = rms.max() * .12; sl = 15 / float(bpm)
    for b in range(int(bars)):
        row = []
        for s in range(16):
            i = int((float(t0) + (b * 16 + s + .5) * sl) * sr / hop); w = slice(max(0, i - 3), i + 4)
            row.append(name(librosa.hz_to_midi(np.median(f[w]))) if i + 4 < len(f) and np.median(rms[w]) > g else "-")
        print(f"  {b + 1:2d} " + " ".join(f"{v:>4}" + (" |" if k % 4 == 3 else "") for k, v in enumerate(row)))
def chroma(p, bpm, t0, bars=8):
    import librosa
    x, sr = load(p); C = librosa.feature.chroma_cqt(y=x, sr=sr, hop_length=1024); h = 120 / float(bpm); tot = np.zeros(12)
    for b in range(int(bars) * 2):
        a = int((float(t0) + b * h) * sr / 1024); v = C[:, a:int(a + h * sr / 1024)].mean(1); tot += v
        print(f"  {b // 2 + 1}.{b % 2 + 1} " + " ".join(f"{NN[i]}:{v[i] / v.max():.2f}" for i in np.argsort(-v)[:5]))
    mj = np.array([6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88]); mn = np.array([6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17])
    k = sorted(((np.corrcoef(np.roll(q, i), tot)[0, 1], NN[i] + s) for i in range(12) for q, s in ((mj, " major"), (mn, " minor"))), reverse=True)[:4]
    print("key guesses:", ", ".join(f"{b} {a:.2f}" for a, b in k))
def mel(p, bpm, t0, bars=4):
    import librosa
    x, sr = load(p); C = np.abs(librosa.cqt(x, sr=sr, hop_length=512, fmin=librosa.midi_to_hz(48), n_bins=60)); sl = 15 / float(bpm); g = np.percentile(C, 97)
    for b in range(int(bars)):
        for s in range(16):
            i = int((float(t0) + (b * 16 + s + .45) * sl) * sr / 512)
            if i >= C.shape[1]: return
            v = C[:, max(0, i - 2):i + 3].mean(1); pk = [k for k in range(1, 59) if v[k] > g and v[k] >= v[k - 1] and v[k] >= v[k + 1]]
            print(f"{b + 1}.{s + 1:02d} " + " ".join(name(48 + k) for k in sorted(pk, key=lambda k: -v[k])[:5]))
MB = [("sub20-60", 20, 60), ("808 60-120", 60, 120), ("lowmid-400", 120, 400), ("mid-2k", 400, 2000), ("pres-6k", 2000, 6000), ("air-16k", 6000, 16000)]
def mixd(p):
    import pyloudnorm as pl
    x, sr = load(p, False); m = x.mean(1); x2 = x if x.shape[1] == 2 else np.repeat(x, 2, 1); r = np.sqrt(np.mean(m ** 2)) + 1e-12
    s = (x2[:, 0] - x2[:, 1]) / 2
    return {"lufs": round(pl.Meter(sr).integrated_loudness(x2), 1), "peak": round(db(np.abs(x2).max()), 1), "crest": round(db(np.abs(m).max() / r), 1), "width": round(db(np.sqrt(np.mean(s ** 2)) / r), 1), "bands": {n: round(db(np.sqrt(np.mean(bp(m, sr, a, b) ** 2)) / r), 1) for n, a, b in MB}}
def mix(p, *_): print(json.dumps(mixd(p)))
if __name__ == "__main__":
    c = {"fetch": fetch, "prep": prep, "map": cmap, "frames": frames, "sheet": sheet, "clip": clip, "tempo": tempo, "grid": grid, "bass": bass, "chroma": chroma, "mel": mel, "mix": mix}
    if len(sys.argv) < 3 or sys.argv[1] not in c: sys.exit(__doc__)
    HEAVY = ("prep", "sheet", "clip")  # models and full video decodes: one at a time on this machine
    if sys.argv[1] in HEAVY:
        import fcntl
        lock = open(ROOT + "/.heavy.lock", "w"); fcntl.flock(lock, fcntl.LOCK_EX)
    c[sys.argv[1]](*sys.argv[2:])
