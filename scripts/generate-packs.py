#!/usr/bin/env python3
"""Render the original openstudio sample pack using Python's standard library."""

import argparse
import math
import random
import struct
import wave
from pathlib import Path

RATE = 44_100
ROOT = Path(__file__).resolve().parents[1] / "assets" / "packs"
TAU = math.tau


def render(seconds, voice):
    return [voice(frame / RATE) for frame in range(round(seconds * RATE))]


def tone(cycles):
    return math.sin(TAU * cycles)


def sweep(t, low, high, decay):
    return low * t - (high - low) * decay * math.expm1(-t / decay)


def envelope(t, attack, decay):
    return -math.expm1(-t / attack) * math.exp(-t / decay)


class Noise:
    """Seeded white noise through a pair of one-pole filters."""

    def __init__(self, seed):
        self.random = random.Random(seed)
        self.upper = 0.0
        self.lower = 0.0

    def band(self, low, high):
        white = 2 * self.random.random() - 1
        self.upper += -math.expm1(-TAU * high / RATE) * (white - self.upper)
        self.lower += -math.expm1(-TAU * low / RATE) * (self.upper - self.lower)
        return self.upper - self.lower


def kick(seconds, low, high, drop, decay, drive, click, seed):
    noise = Noise(seed)

    def voice(t):
        phase = sweep(t, low, high, drop)
        body = envelope(t, 0.0007, decay) * (tone(phase) + 0.13 * tone(2 * phase))
        transient = click * envelope(t, 0.0003, 0.007) * noise.band(1400, 8000)
        return math.tanh(drive * (body + transient))

    return render(seconds, voice)


def tuned_808(freq, seconds, decay, drive):
    def voice(t):
        phase = sweep(t, freq, 116, 0.015)
        body = tone(phase) + 0.16 * tone(2 * phase) + 0.07 * tone(3 * phase)
        return math.tanh(drive * body * envelope(t, 0.003, decay))

    return render(seconds, voice)


def snare(seconds, pitch, decay, snap, seed):
    noise = Noise(seed)

    def voice(t):
        phase = sweep(t, pitch, 1.65 * pitch, 0.006)
        shell = (tone(phase) + 0.4 * tone(1.63 * phase)) * envelope(t, 0.0008, 0.039)
        wires = 1.8 * noise.band(780, snap) * envelope(t, 0.0013, decay)
        return math.tanh(1.1 * (0.65 * shell + wires))

    return render(seconds, voice)


def clap(seconds, spread, brightness, seed):
    noise = Noise(seed)
    tail = Noise(seed + 1)

    def voice(t):
        bursts = sum(
            envelope(t - offset, 0.0005, 0.0045) * level
            for offset, level in [(0, 0.7), (spread, 0.82), (2.1 * spread, 1.0)]
            if t >= offset
        )
        room = envelope(max(t - 2 * spread, 0), 0.003, 0.039)
        return math.tanh(bursts * noise.band(650, brightness) + room * tail.band(900, 5400))

    return render(seconds, voice)


def metal(seconds, decay, low, scale, seed):
    noise = Noise(seed)
    rng = random.Random(seed + 10)
    partials = [(scale * f, rng.random()) for f in (2939, 4103, 5297, 6373, 7027, 8363)]

    def voice(t):
        ring = sum(tone(freq * t + phase + 0.17 * tone((71 + freq / 90) * t))
                   for freq, phase in partials) / 6
        wash = noise.band(low, 13_500) * envelope(t, 0.0008, decay)
        ping = ring * (0.58 * envelope(t, 0.0005, decay * 0.56))
        return wash + ping

    return render(seconds, voice)


def percussion(seconds, freq, decay, modes, strike, seed):
    noise = Noise(seed)

    def voice(t):
        phase = sweep(t, freq, freq * 1.55, 0.012)
        body = sum(level * tone(phase * ratio) * envelope(t, 0.0007, decay / ratio)
                   for ratio, level in modes)
        return body + strike * noise.band(1500, 7100) * envelope(t, 0.0003, 0.009)

    return render(seconds, voice)


def shaker(seed):
    noise = Noise(seed)

    def voice(t):
        first = envelope(t, 0.006, 0.022)
        second = envelope(max(t - 0.031, 0), 0.013, 0.034)
        return (0.62 * first + second) * noise.band(3700, 12_500) * (0.85 + 0.15 * tone(79 * t))

    return render(0.19, voice)


def noise_sweep(seconds, rising, pitched, seed):
    noise = Noise(seed)

    def voice(t):
        progress = t / seconds
        color = progress if rising else 1 - progress
        band = noise.band(130 + 1350 * color, 480 * 19 ** color)
        edge = min(1, t / 0.09, (seconds - t) / 0.045)
        cycles = 57 * t + 56 * (t / seconds) ** 3
        voices = (tone(cycles) + 0.6 * tone(cycles * 1.01)) if pitched else 0
        return edge * (0.26 + 0.74 * color) * (band + 0.30 * voices)

    return render(seconds, voice)


def impact(seed):
    noise = Noise(seed)

    def voice(t):
        body = 0.74 * tone(sweep(t, 39, 137, 0.049)) * envelope(t, 0.002, 0.24)
        debris = noise.band(85, 4600 * math.exp(-2.2 * t)) * envelope(t, 0.002, 0.27)
        return math.tanh(1.7 * (body + debris))

    return render(1.13, voice)


def pitched(freq, seconds, harmonics, decay, brightness, detune):
    def voice(t):
        phase = freq * t
        level = envelope(t, 0.004, decay)
        signal = sum(
            level * gain * math.exp(-brightness * (order - 1) * t)
            * (tone(order * phase) + detune * tone(order * phase * 1.004))
            for order, gain in enumerate(harmonics, start=1)
        )
        return math.tanh(1.18 * signal)

    return render(seconds, voice)


def finish(samples, level, fade=0.013):
    mean = math.fsum(samples) / len(samples)
    fade_in, fade_out = round(0.001 * RATE), round(fade * RATE)
    last = len(samples) - 1
    signal = [(value - mean) * min(1, i / fade_in, (last - i) / fade_out)
              for i, value in enumerate(samples)]
    gain = level / max(map(abs, signal))
    return [gain * value for value in signal]


def drum_loop(hits, bpm, bars):
    step_seconds = 60 / bpm / 4
    output = [0.0] * round(bars * 16 * step_seconds * RATE)
    for sound, level, steps in hits:
        for index, step in enumerate(steps):
            start = round(step * step_seconds * RATE)
            velocity = level * (1.0, 0.76, 0.90, 0.68)[index % 4]
            for offset, frame in enumerate(sound):
                output[(start + offset) % len(output)] += velocity * frame
    return [math.tanh(1.25 * frame) for frame in output]


def pack():
    low_kick = finish(kick(0.36, 51, 198, 0.017, 0.080, 1.48, 0.48, 11), 0.90)
    hard_kick = finish(kick(0.24, 59, 282, 0.011, 0.057, 1.95, 0.77, 12), 0.91)
    dry_snare = finish(snare(0.26, 179, 0.046, 8500, 21), 0.84)
    room_clap = finish(clap(0.29, 0.010, 7500, 31), 0.83)
    tight_hat = finish(metal(0.083, 0.021, 5100, 1.12, 41), 0.69)
    open_hat = finish(metal(0.48, 0.105, 3700, 1.06, 43), 0.73)
    pocket_shaker = finish(shaker(56), 0.68)
    rim = finish(percussion(0.15, 704, 0.025, [(1, 1.0), (2.61, 0.46)], 0.82, 51), 0.78)
    sub = finish(tuned_808(32.7032, 1.72, 0.52, 1.85), 0.90, fade=0.055)
    wavs = {
        "Drums/Kicks/Kick - Deep.wav": low_kick,
        "Drums/Kicks/Kick - Hard.wav": hard_kick,
        "Drums/Kicks/Kick - Short.wav": finish(kick(0.17, 66, 240, 0.008, 0.036, 1.34, 0.62, 13), 0.88),
        "Drums/808/808 - Round [C1].wav": sub,
        "Drums/808/808 - Driven [E1].wav": finish(tuned_808(41.2034, 1.51, 0.43, 2.9), 0.90, fade=0.055),
        "Drums/808/808 - Long [G1].wav": finish(tuned_808(48.9994, 1.98, 0.64, 1.42), 0.88, fade=0.055),
        "Drums/Snares/Snare - Dry.wav": dry_snare,
        "Drums/Snares/Snare - Bright.wav": finish(snare(0.32, 218, 0.067, 12_000, 22), 0.85),
        "Drums/Claps/Clap - Room.wav": room_clap,
        "Drums/Claps/Clap - Tight.wav": finish(clap(0.18, 0.006, 9800, 33), 0.80),
        "Drums/Hats/Hat - Closed Tight.wav": tight_hat,
        "Drums/Hats/Hat - Closed Soft.wav": finish(metal(0.12, 0.034, 4150, 0.91, 42), 0.61),
        "Drums/Hats/Hat - Open.wav": open_hat,
        "Drums/Cymbals/Ride - Bell.wav": finish(metal(0.94, 0.23, 2650, 0.68, 44), 0.72, fade=0.045),
        "Drums/Cymbals/Crash - Wash.wav": finish(metal(1.58, 0.34, 2100, 0.94, 45), 0.77, fade=0.07),
        "Drums/Percussion/Rim - Wood.wav": rim,
        "Drums/Percussion/Tom - Low.wav": finish(percussion(0.44, 89, 0.103, [(1, 1.0), (1.48, 0.31)], 0.49, 52), 0.85),
        "Drums/Percussion/Tom - High.wav": finish(percussion(0.31, 137, 0.073, [(1, 1.0), (1.57, 0.37)], 0.62, 53), 0.82),
        "Drums/Percussion/Conga - Skin.wav": finish(percussion(0.23, 207, 0.048, [(1, 0.86), (1.78, 0.33), (2.39, 0.23)], 0.98, 54), 0.78),
        "Drums/Percussion/Shaker - Pocket.wav": pocket_shaker,
        "FX/Riser - Air.wav": finish(noise_sweep(1.34, True, True, 61), 0.76),
        "FX/Impact - Sub.wav": finish(impact(62), 0.88, fade=0.054),
        "FX/Sweep - Down.wav": finish(noise_sweep(1.08, False, False, 63), 0.73),
        "Instruments/Synth/Pluck - Glass [C4].wav": finish(pitched(261.6256, 0.57, [1, 0.28, 0.31, 0, 0.26, 0, 0.16], 0.16, 1.4, 0.27), 0.83),
        "Instruments/Synth/Lead - Soft [A3].wav": finish(pitched(220, 0.78, [1, 0.50, 0.29, 0.15, 0.12, 0.07], 0.24, 0.74, 0.38), 0.83),
        "Instruments/Bass/Bass - Pulse [C2].wav": finish(pitched(65.4064, 0.56, [1, 0.14, 0.41, 0.09, 0.23, 0.06, 0.08], 0.16, 1.85, 0.08), 0.88),
        "Instruments/Bass/Bass - Sub [F1].wav": finish(pitched(43.6535, 0.93, [1, 0.25, 0.17], 0.30, 1.05, 0.03), 0.90),
    }
    grooves = {
        "Break": [(hard_kick, 0.91, [0, 6, 10, 16, 22, 28, 30]),
                  (dry_snare, 0.75, [4, 12, 20, 28]),
                  (tight_hat, 0.42, [2, 4, 6, 8, 10, 13, 14, 18, 20, 22, 24, 26, 29, 30]),
                  (rim, 0.34, [3.2, 11.3, 15.1, 23.2, 27.3])],
        "Four": [(low_kick, 0.95, range(0, 32, 4)), (room_clap, 0.68, [4, 12, 20, 28]),
                 (open_hat, 0.49, range(2, 32, 4)), (pocket_shaker, 0.35, range(1, 32, 2))],
        "Half Time": [(sub, 0.77, [0, 16]), (hard_kick, 0.52, [0, 7, 16, 23, 26]),
                      (room_clap, 0.80, [8, 24]),
                      (tight_hat, 0.47, [2, 4, 6, 9, 10, 12, 14, 14.5, 18, 20, 22, 25, 26, 28, 30, 31, 31.5])],
    }
    for name, hits in grooves.items():
        wavs[f"Loops/{name} - 140 BPM.wav"] = finish(drum_loop(hits, 140, 2), 0.91, fade=0.002)
    return wavs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT)
    args = parser.parse_args()
    for name, samples in pack().items():
        path = args.output / name
        path.parent.mkdir(parents=True, exist_ok=True)
        pcm = [round(frame * 32767) for frame in samples]
        with wave.open(str(path), "wb") as file:
            file.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
            file.writeframes(struct.pack(f"<{len(pcm)}h", *pcm))


if __name__ == "__main__":
    main()
