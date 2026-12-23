---
name: beat-evilgiane
description: Build an original beat in the evilgiane x xaviersobased (Surf Gang) style in FeatherDAW. Sparse jerk drums, a huge flat mono 808 and one plain loop made strange by a bar-locked effect (a rising saw volume chop on a square arp, or the whole melody at half speed). Use when asked for an evilgiane, xaviersobased, Surf Gang, #HEAVENSGATE, New York jerk or "surf" type beat.
---

# evilgiane x xaviersobased type beat

Sources for every hard number: **ref** is one tutorial ("how to make an evilgiane x xaviersobased type beat", two loops), **owner** is the owner's jerk reference notes, **ours** is two rendered beats built from them (riptide, salt air). Nobody has checked the renders by ear yet, so treat **ours** as "this measured right", not "this sounds right".

## Feel
Very few parts, each a little odd. A simple chord loop is run through one time or volume effect that resets on the bar, over a sub that owns the mix. The drums leave holes, and the grid tempo is twice what the body feels.

Three things that break it:
1. No bar-locked shaper on the melody. Without it this is an ordinary synth loop.
2. Busy hats. Running 8ths or 16ths at 150+ read as dnb (owner rejected this).
3. A small or legato 808. It must be the loudest thing, with silence before each new note.

## Fixed
- **Felt tempo** 70 to 105. Either write at the felt tempo (jerk kit, about 100 to 105, owner 102.5) or at double with half-time drums (148 to 158 grid, felt 74 to 79, ref 158).
- **Skip cell** 3-3-4-3-3: hits on 16th steps 0, 3, 6, 10, 13 of the felt bar, with the gap after step 6 kept empty (ref and owner agree).
- **808**: mono, sine-like, level held for the whole note, 1 to 1.7 steps of silence before the next note (ref). Roots between B0 and A1. No slides.
- **No closed hats at all** in the half-time form (ref). In the jerk form the hat plays only the skip cell (owner).
- **Signature effect**, one of two, always synced to the bar. Settings in Effects below.
- **No swing**, no rolls, no risers (ref).

## Choose
Pick a fresh combination every time. Do not reuse the two example beats' key, tempo, hook notes or lead sound.

| Decision | Options |
|---|---|
| Form | jerk at felt tempo, or half-time at double tempo |
| Tempo | jerk 98 to 106. Half-time 140 to 160 grid |
| Key | 808 root from B0 to F1: B, C, C#, D, Eb, E, F |
| Mode | natural minor, or major with open add9 and sus stacks (no thirds) |
| Progression | see Harmony: 5 minor and 4 major shapes |
| Hook effect | saw chop, half speed, or one per section (chop in hooks, half speed in the break) |
| Ramp count | 4 per bar (ref), 2 per bar, or 3+3+2 drawn by hand |
| Lead | hollow square, narrow pulse, chip lead, music box, toy piano, glass pluck |
| Second idea | hollow flute or whistle line, toy piano repeated notes, a drum switch, the hook an octave up |
| Drum cell | one of the variation cells below, changed every 4 or 8 bars |
| 808 shape | A, B or C below, a different one per section |
| Wear | Dustdeck Wear 0.2 to 0.4, crusher mix 0 to 0.3 |
| Mood | cold and hypnotic, wistful, numb, eerie |
| Length | 44 to 72 bars, 1:15 to 2:15 |

## Drums
One character per 16th. `x` hit, `o` soft, `-` ghost.

**Jerk form** (felt tempo, owner):
```
hat    x..x..x...x..x..      alternate velocity: X..o..x...X..o..
clap   ....x.......x...      layer a short snare 30 to 40 ms late, quieter
kick   x.....x.....x...      only where the 808 attacks, short and low in level
```
**Half-time form** (double tempo, two bars are one cell, ref):
```
snare     x.....x.....x... | ................
open hat  x............... | ....x.....x.....
```
The open hat is cut dead after 3 steps (about 300 ms). No kick: the 808 attack is the kick.

Variation cells (use, do not stack):
1. Hat end turn: `x..x..x...x.xo..` in every fourth bar.
2. Thin hat: `x.....x...x..o..` for a verse.
3. Extra open hat on step 6 of every second cell: `x.....o.........`.
4. Snare loses step 12 in the last cell of 8 and gets a ghost on step 14 of the empty bar.
5. Switch section, 8 bars, no open hat: kick `x.....x...x.....` then `x...x...........`, clap on step 8, snare ghosts on 3 and 14.
6. Half-time bar in the jerk form: hats stop after step 6, one clap on 12.

Fills are drop-outs: empty the last half bar or the last whole bar of a section (drums and 808), with one reversed sound leading back in.

## 808
Lengths in 16ths. Degrees of the key. Leave at least one step empty before every new note.
- **A, long long held**: 1 at step 0 (len 5), 1 at 6 (len 5), a new degree at 12 held 8 to 11 steps over the bar line, then silence, then two pickups at 10 and 13 of the next bar.
- **B, quick start**: 1 at 0, 3, 6 (len 2.4 each), 1 at 10 (len 5), then one note held 12 steps in the next bar.
- **C, step down and sit**: 4, 4, 3 on steps 0, 6, 12, then 1 held for most of the next three bars (ref).
Root moves that worked: minor i, VI, v pickup (E, C, B). Major I, vi, IV, V (D, B, G, A).
Check the render with a pitch tracker: a sampled 808 often starts several semitones high for one step, which is fine, but the held pitch must be the written note.

## Harmony and melody
Chords are two or three notes with no third: bare fifths, add9, a root with the major seventh above it (ref).
- Minor: i VI III VI (ref). i VI III VII. i VI iv v. i v VI VI. i III VII VI.
- Major: IV I/3 vi (ref). I I vi IV, then I I IV Vsus. IV V vi vi. I iii IV IV.
- Half a bar per chord in the jerk form, one or two bars per chord in the half-time form.

**Chop hook**: write 8th notes at 63 % length, four per chord: root, upper note, root an octave up, upper note an octave up. The chop makes the 2nd and 4th the loud ones, so the upper notes are the tune. Read the loud notes on their own: they must be a tune, not an octave rocking on one note. What works: one repeated pedal note answered by a top line that falls by step over the bars (ours: pedal B, top line G, F#, E, D), with a turn in bar 4.
**Half-speed hook**: write the tune as it should sound, then squeeze it into the first half of each bar (step / 2, length / 2, one octave up). Only that half is ever heard. Put attacks on sounding steps 0, 6, 12 and answer on 4 and 10 so the tune rides the drum cell. 2 to 3 attacks per sounding bar, one peak note per 8 bars, end the phrase on a held 2nd or 5th.
**Second idea**: starts after beat 1, 2 to 4 attacks per bar, a falling call and a rising answer that holds its top note. Or one pitch repeated in quarter notes, 3 to 5 times, then a leap.
Velocity 0.6 to 0.95 with the peak note loudest. Never a row of equal notes outside the arp.

## Sounds
| Role | FeatherDAW | Or search samples for |
|---|---|---|
| Chop lead | `Synth/Hollow Square` with Attack 0.5 ms, Sustain 100 %, Release 15 ms, Cutoff 3.6 kHz | "square lead", "chip lead", one oscillator, no unison |
| Chord bed | `Stack/Jerk Saw Pluck` with Hyper Voices 3, Detune 0.12, Osc 4 sine on, Env 1 Decay 1350 ms | "saw pluck", "key pluck" with a sub octave |
| Half-speed lead | `Prism/Tin Music Box` (sounds an octave above the key written) | "music box", "glass pluck", "bell pluck", short and clicky |
| Half-speed lead body | same notes on `Bellwood/Dusty Kalimba` (Decay 900 ms, 7 cents flat), louder than the music box, whose Amp Decay drops to 420 ms. Half speed doubles every decay, so a bell alone turns into an organ: level range 4 dB against 12 with the layer [ours, reference 11] | "kalimba", "wood pluck", "felt pluck" |
| Toy layer | `Atlas/Toy Upright` | "toy piano", "kalimba" |
| Second lead | `Atlas/Hollow Flute` | "flute lead", "whistle", hollow and thin |
| 808 | long sine 808 sample, root measured with `sample_analysis`, mono, cut itself, Release 35 to 60 ms | "long 808", "sub 808", sustain over 1.5 s, little distortion |
| Snare, clap | very short dry snare (under 80 ms), tight clap | "rip snare", "jerk snare" |
| Hat | one dry closed tick, one open hat about 0.4 s | "jerk hat", "open hat short" |

Avoid supersaws, wide pads, FM plucks with clangy partials, and bells with long tails.

## Effects
- **Saw chop**: `openstudio.slackline` on the lead, `Length: 1 bar`, `Trigger: Free`, then `set_stutter_pattern` slot 1 with volume `[[0,0],[0.25,1],[0.25,0],[0.5,1],[0.5,0],[0.75,1],[0.75,0],[1,1]]` and time `[[0,1],[1,1]]`. Rendered level per beat (ours): first 8th -13 to -9 dB, second 8th -3 to 0 dB, gaps below -20 (ref: -21 to -10, then -3.5 to 0). A tremolo or sidechain pump is wrong: the ramp must rise and reset hard on the beat.
- **Half speed**: `openstudio.slackline` on the melody bus, `Length: 1 bar`, `Trigger: Free`, `Time mix` 0.8 to 0.91 (ref), time `[[0,1],[1,0.5]]`, volume `[[0,1],[1,1]]`.
- **Use `Trigger: Free`.** With `Trigger: Bar` a headless render comes out off pitch (ours: A4 gave 194 Hz, not 220). `Free` stays aligned when the song starts at bar 1.
- **Order on the half-speed bus** (ref): delay `Sync: 1/8D`, Feedback 0.5, Mix 0.37, feedback low-pass 3 kHz, then half speed, then wear (crusher Bits 11, Rate 16 kHz, Mix 0.28, then Dustdeck Wear 0.35, Wow 0.2, Saturation 0.3).
- Lead before the chop: distortion `Tube`, Drive 9 dB, Tone 6 kHz. After it: a quiet `1/8D` delay, Mix 0.16.
- 808: soft clipper Input 2 to 5 dB. If 120 to 400 Hz climbs, lower Input and dip 190 Hz by 5 dB. Never low-cut the 808, and ignore `mix_analyze` EQ advice for it.
- Master: soft clipper Input 1 to 2 dB at threshold -3 dB, limiter ceiling -1.2 dB.

## Arrangement
Layers swap every 4 or 8 bars. Two melodic layers together only at the last hook.
- Jerk form, 44 bars (ours): intro 4 (melody under an opening low-pass, hats alone in the last 2), hook 8, verse 8 (hook lead out, second idea in for the last 4), hook 8, break 4 (no drums or 808, lead through half speed), hook 8 (lead and second idea trade 2-bar turns), outro 4 (filter closes).
- Half-time form, 72 bars (ours): intro 8, hook 16, verse 16 (hook out for 8, toy layer in), switch 8 (cell 5 with 808 shape B), hook 16, outro 8.
- Name every channel, pattern and mixer track, and set a marker per section.

## Mix targets
| | LUFS | Crest | 20-60 | 60-120 | 120-400 | 400-2k | 2-6k | 6-16k |
|---|---|---|---|---|---|---|---|---|
| ref (unfinished, nearly all sub) | -10.9 | 5.9 | -0.7 | -10.2 | -16.4 | -23.4 | -28.6 | -28.8 |
| ours | -10.6 to -11.1 | 6.7 to 8.8 | -0.9 | -12.4 | -13 | -14.5 | -24 | -20 to -23 |

Keep the sub band within 1.5 dB of the full mix and the melody 10 to 14 dB under the 808 (ref has 21, which vanishes on small speakers). 808 and kick mono. Peak at or under -1 dBFS. Set levels with the faders first: a first build with master drive 3 dB and limiter gain 4 dB came out at -5.9 LUFS and clipped flat.

## Check
1. Does a tempo tool rank the felt tempo first (ours: 74.0 over 148.0, 103.0)?
2. Do the high-band hits fall only on the skip cell, with nothing between steps 7 and 9?
3. Does the 808 track read the written notes, with an empty step before each new one?
4. Chop: is the second 8th of each beat at least 8 dB louder than the first?
5. Half speed: does a test note come out exactly one octave down, and does the hook read the same at the first and last hook?
6. Is the sub band the loudest band in every full section, and the peak under -1 dBFS?
7. Does at least one layer leave or enter at every 4 or 8 bar line?

## Avoid
- Running closed hats, hat rolls or triplets: dnb or trap.
- Clap on 2 and 4 over a four-on-the-floor kick: club or jersey.
- 808 slides on every note: drill. Short 808 stabs: plugg.
- Supersaws and wide pads: rage or hyperpop. Sweet full seventh chords with bells: pluggnb.
- Falling ramps or a smooth pump in place of the rising saw.
- Stacking every layer in the hook. The style swaps parts.
