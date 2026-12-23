---
name: beat-lilshine
description: Build an original lil shine / malice type beat in FeatherDAW. Soft ninth chords in a major key float over a near-sine 808 that holds one note that is not the root, many thin quiet ROM-synth layers smeared into one bed, a filtered kick with its own line, a half-time clap that skips a bar, the whole beat tuned 30 to 60 cents flat and a master flanger sweep as the transition. Use when asked for a lil shine, malice, "smooth pluggnb", floaty or hazy plugg, pedal 808, detuned or "pitched down 50 cents" type beat at 135 to 150 BPM felt half time.
---

# Lil shine beat

Hard numbers are tagged: [ref] measured or read from one reference (prodsalwyd's "how to actually make lil shine/malice type beats", 140 BPM, B flat major, FL Studio), [ours] from our two renders (142 BPM D major, 150 BPM E major). Untagged lines are craft advice. Only one video was studied and nobody has listened to our renders, so treat [ours] as "measured right", not "approved".

## Feel

Plain major-key chords drift over a bass that will not land. The 808 holds one note, usually the fifth, while the chords change above it, so every bar sounds suspended. Six to eight small, slightly flat parts blur into one warm bed far behind a clean sub, and the drums are gentle and full of holes. The producer's words are "smooth", "simple" and "R&B esque" [ref].

Three things break it:
1. An 808 that follows the chord roots. That is pluggnb or emoplugg [ref for the pedal, the reading is ours].
2. Hard low end or bright drums. Kick and 808 both have their highs cut, and the clap is soft [ref].
3. Full drums. No clap in one bar of four, few hats, no rolls [ref].

## Fixed

Steps are 16 per bar, counted from 0.

- Tempo is written at 135 to 150 and felt at half. Clap on step 8 only [ref 140, ours 142 and 150].
- No swing, no triplets in the drums [ref].
- The clap is missing in one bar of every four [ref: bar 2].
- Major key, diatonic chords, nothing borrowed. Five-note close voicings between MIDI 48 and 71 with one tone held through every chord [ref, ours].
- Two chords per two bars. The second one arrives 4 to 6 steps into the even bar: 20 + 12 steps [ref], 22 + 10 [ours].
- 808 pedal: one note for 75 to 85 percent of the sounding time (F for 72 of 96 steps [ref], A for 83 percent [ours]). It is not the root of the key.
- 808 tone is close to a sine with a flat envelope: 120 to 400 Hz sits 26 dB under the sub [ref], 21 and 22 dB [ours]. Mono, glide about 200 ms, two or three overlapping notes glide per 8 bars [ref].
- Real silence between 808 notes, 2 to 8 steps, several times per 8 bars [ref].
- The whole beat is flat: melody, 808 and all. 45 to 50 cents [ref], 45 and 35 [ours].
- The transition is a flanger on the master whose mix jumps up for the bar before a new section and snaps back to 0 on the downbeat [ref].

## Choose

Pick a fresh combination every time. The examples in this file are two points in the space, not the answer: do not reuse their keys, tempos, chord orders or hook shapes.

| Decision | Options |
|---|---|
| Tempo | 135 to 150. Slow end is sleepier, fast end is lighter |
| Key | Any major key where the pedal note lands between E1 and B1 (41 to 62 Hz) |
| Pedal | the 5th for the whole loop; the 2nd (darker); the 2nd for 8 bars then the 5th for 8; the 5th with one bar on the 6th |
| Chords | choose 2 to 4 from ii9, Iadd9 over its 3rd, vi7, IVmaj9, iii7, IVmaj7 with a 6th. Avoid a chord whose root is the pedal note |
| Chord rhythm | 20 + 12, 22 + 10, 24 + 8, or 16 + 16 with the change pushed one 8th early |
| Common tone | the 5th, the 3rd or the 2nd of the key on top of every chord |
| Detune | -30 to -60 cents |
| Lead sound | steel or nylon guitar with light wah and delay; soft sine with a music box on top; toy piano; flute or ocarina; celeste |
| Bed layers | always EP and choir, then 3 to 5 of: pluck or nylon line, string or flute drone, wah guitar siren, music box cells, harp cells, toy or upright piano |
| Clap hole | bar 2; bar 4; bars 2 and 4 of eight with a ghost clap at the end of bar 8 |
| Kick | 5 to 8 hits per 4 bars, about half of them away from the 808 starts |
| Hat hole | half a bar of silence somewhere in each 4 bars; choose where |
| Flanger | one bar or half a bar, before every 8 or 16 bars |
| Mood | sleepy and warm; bright and childlike; wistful (pedal on the 2nd, more vi7) |

## Drums

Essential grid [ref], then change everything that is not marked essential.

```
clap  ........X.......   step 8, full velocity, missing in one bar of four   (essential)
hat   ..x...x...x.....   8th-note offbeats, 3 to 5 hits per bar              (essential: gaps)
kick  own syncopated line, never just under the 808                          (essential)
```

Variation cells, one bar each. Mix them over 4 bars and leave the holes in.

```
kick A  X......x........     kick B  ..X.......x.....     kick C  X.....x.........     kick D  ....X......x....
kick E  X.........x.....     kick F  ......X......x..     kick G  X..x............
hat A   x.....x...x.....     hat B   ..x...x.......x.     hat C   ..x...x...x..xx.     hat D   x.....x...x...o-
hat E   ........x...x...     hat F   x...x.......x.x.     hat G   ..x...x..xx...o-
perc    one or two hits of rim, conga, snap or shaker per bar, placed in the gaps, never a pattern of their own
```

- One short run of two or three 16th hats per 4 bars. Fade the last two hats of bar 4 to about 60 and 45 percent [ref]. The only fill is two or three perc hits around a clap or around the missing one. No rolls [ref].
- Kick 100 percent velocity, everything else near 78 percent with 4 percent random spread [ref, ours]. One quiet chant with delay per 8 bars is optional [ref].

## 808

Write the pedal first, then two to four passing notes per 8 bars. Degrees are of the major key. Three shapes that worked:

1. Long holds [ours, beat 1]: `5` for 14 steps, rest, `5` from step 2 of the next bar for 10, `5` for 12, then `4` for 6 gliding up into `5`. Second half: the same, then `6` for 5 steps in bar 7 and a pickup `5`, `1`, `7` (high, 3 steps each, gliding) that falls back to the pedal on the downbeat.
2. Re-strikes [ours, beat 2]: `2` for 10 steps plus a short hit on step 12, next bar silent until step 6, then 10 steps. Bar 4: `2` then a glide down to `1` for 6 steps. Bar 8 walks `2`, `4`, `5` and the next 8 bars repeat the shape on `5`, ending `5`, `4`, `2`.
3. The reference shape [ref]: `1` for 6 steps then `5` for 18, `5` for 12, `5` for 12 from step 4. Second half adds `7` between `1` and `5` and ends with `5` gliding up to `2`. Use the idea, not these notes.

- Give a glide note an overlap with the note before it, mono on, `slide_ms` 190 to 240, note `glide: "portamento"` [ours].
- The kick lands on about half of the 808 starts and never on all of them [ref 5 of 12, ours 4 of 8].
- Check: mute everything but 808 and chords. If the bass moves when the chord moves, rewrite it.

## Harmony and melody

- Voicings that worked [ours]: in D, `G3 B3 D4 F#4 A4`, `F#3 A3 C#4 E4 A4`, `E3 G3 B3 D4 F#4`, `F#3 A3 D4 E4 A4` (IVmaj9, iii7, ii9, Iadd9/3). In E, `G#3 B3 E4 F#4 G#4`, `G#3 B3 C#4 E4 G#4`, `A3 C#4 E4 F#4 G#4` (Iadd9/3, vi7/5, IVmaj7 add 6). The reference is ii9 and Iadd9/3, then ii9 and vi7.
- Flat velocity, no strum, chords never stop [ref]. The choir plays the top three notes an octave up [ref: the same notes an octave up].
- The reference has no single hook: eight simple parts that only make sense together, 11 dB under the 808 [ref]. That reads as empty on small speakers, so give one part a real tune and keep the rest as bed.
- Hook rules: 8 bars, range of a 9th or less, 3 to 5 notes per bar, a rest in every bar or a clear breath every two. Lean on degrees 7, 1, 2 and 3, and use the half step 7 to 1 at least once [ref for the degrees]. Bars 1 to 2 ask, bars 3 to 4 answer, bars 5 to 7 repeat with one grace note, bar 8 changes and ends on a note the next bar can pick up. Write it as one line of note names first: a scale run or one repeated note gets rewritten.
- Bed parts [ref shapes]: a slow inner line on three pitches with a 2-bar phrase and one higher note every fourth bar. A drone on the pedal note two or three octaves up with one neighbour note. Two neighbouring pitches alternating every 8 steps. Cells of 3 or 4 short bell notes with half a bar of rest between them, answering the ends of hook phrases. Grace notes half a step long.
- No other part may hold a note a semitone from a held hook note in the same octave. Revoice the choir, not the tune [ours]. End the first answer on the 5th and let only the repeat come home to 1: a hook that lands on the tonic every two bars sounds too happy [ours].
- A second idea for the middle: new chords from the same key over the same pedal (for example ii, iii, IV climbing two bars each), and a new tune that reuses one cell of the hook on another instrument.

## Sounds

Measure every lead once: several presets sound an octave above the written key (`Atlas/Frost Music Box`, `Tri Osc/Music Box`, `Atlas/Ice Celeste`, `Atlas/Ghost Choir`, `Xenology/Plugg Music Box`) [ours].

| Role | FeatherDAW | In a sample library, search for |
|---|---|---|
| EP chords | `Atlas/Velvet Tine EP` with chorus, `Xenology/Late Night Tine` with slow auto-pan | chorused 90s electric piano, "Psycho EP", XV-5080 or JV keys |
| Choir | `Synth Choir Pad.sfz`, `Choir Ooh Ensemble.sfz`, `Xenology/Hazy Choir Pad` | synth choir, "water choir", ooh pad |
| Inner line | `Strand/Nylon Pluck`, a nylon guitar multisample | synth steel-string guitar, nylon guitar |
| Drone | `Atlas/Velour Strings`, `Atlas/Hollow Flute` | lush strings, soft flute |
| Siren | `Strand/Steel Pluck` through a band-pass filter with a 0.9 Hz LFO | velocity wah guitar |
| Bells | `Atlas/Frost Music Box`, `Atlas/Ice Celeste`, `Tri Osc/Music Box` | music box, celeste, glockenspiel |
| Piano | `Atlas/Toy Upright` | upright piano, toy piano |
| Lead | acoustic archtop or nylon guitar SFZ, `Prism/Halo Sine Lead` | "solo steel" guitar with auto wah, soft whistle or sine |
| 808 | a long flat sample (`xan 808`) with two low-passes, or `Synth/Sub Bass` | "sub" or "sine" 808 with no click and no distortion |
| Kick | a short deep kick, low-passed at 240 Hz | soft or "deep" kick |
| Clap | `luger clap`, `vinso clap` plus a wide snap | Lex Luger clap, soft R&B clap |
| Hat | a small closed hat (`hh - 21`, `hh - flip`) | Lex Luger hi-hat, tight closed hat |

No ROM synth to hand? Make one [ours]: a real recording every 4 or 5 keys at 22.05 kHz and 12 bits, a 50 to 200 ms pitch-locked loop after the attack (0.5 s for strings and choir), linear interpolation, a synthetic decay whose filter closes, then doubler and chorus for width, because the samples are mono. A plucked attack over a looped flute replaced a plain sine lead: energy at 2 to 4 kHz rose from -26 to -16 dB (a reference guitar solo is about -12).

Avoid supersaws, square leads, wide modern pads. The reference is all late-1990s ROM presets [ref].

## Effects

- Detune: write `fine_pitch` (cents) on every note of every channel, drums included [ours]. `Bellwood/Motor Vibes` and `Strand/Kalimba Tine` ignore it, so do not use them here [ours].
- Flanger on the master [ours, from the ref settings]: Rate 0.31 Hz, Delay 2.35 ms, Depth 0.75, Feedback -0.23, Spread 0.33. Automate Mix: 0, up to 0.5 within the first eighth of the sweep bar, hold, back to 0 on the downbeat. It must cover drums and 808 too.
- Master chain in order: soft clipper (Input 1 dB, Threshold -3, effect mix 0.35 to 0.45), waveshaper (Velvet, Drive 2.5 to 3 dB, Mix 0.3 to 0.4), flanger, limiter with 0 dB gain and a -1 dB ceiling [ours; the ref has clipper and shaper each "a little under half"].
- Bed bus: tape with Wow 0.3, Flutter 0.1, Roll-off 6 to 6.5 kHz, then a low-pass you can automate for the drop-out [ours].
- One hall return (Decay 3.6 to 4.2 s, low cut 350 Hz, high cut 5 kHz) fed by the lead and the bells, drone, piano parts at 0.25 to 0.5. EP and choir get their space from chorus [ours]. The reference puts delay plus reverb on the lead and piano and a cathedral reverb on the strings [ref].
- Lead guitar: band-pass filter at 1300 Hz with envelope amount 1.2, mixed 0.35 (a light auto wah), chorus, dotted-eighth delay at 0.2 [ours].
- 808: low-pass filter at 105 Hz plus EQ high cut at 150 Hz for a sample with harmonics. For a pure sine: soft clipper (Input 3, Threshold -8) then high cut at 170 Hz [ours]. The reference uses a high cut read as "80Hz -18.0" [ref].
- 808 on phones [ours]: send the finished 808 to a second mono track with a waveshaper (Lean, Drive 24 dB), two 24 dB per octave low cuts at 220 Hz, high cut 1100 Hz, mixed so 400 to 1000 Hz sits 27 dB under the sub. The sub level does not change.
- No half-time plugin, no tape stop, no vocal chops [ref].

## Arrangement

The reference shows only 16 bars: melody alone for 2, drums and 808 in, flanger at bar 8, a lead added for the second 8 [ref]. A full song that worked twice [ours], 68 bars, about 1:50:

| Bars | Section | What changes |
|---|---|---|
| 4 | Intro | Bed with the low-pass opening. Tease the hook on a bell, or play it alone |
| 8 or 16 | Hook | Everything. If the pedal moves, it moves at bar 9 |
| 16 | Verse | No lead. First 8: EP, inner line, drone or harp. Second 8 adds choir, siren, piano answers |
| 8 | Hook or second half of verse | Add one part the first hook did not have |
| 8 | Second idea | New chords over the same pedal, new tune on another instrument, sparse or no kick |
| 4 | Drop-out | No drums, no 808. Bed low-passed at 1.3 to 2.4 kHz, hook quiet or an octave down |
| 16 | Last hook | Second 8 adds something new: a harmony a third above, a bell doubling the hook, a climbing choir or string line, an 808 octave pop |
| 4 | Ending | EP, choir and the last phrase of the hook. End on a chord that is not the tonic in root position |

Flanger sweep before each new section. Name every channel and pattern, name the mixer tracks, set a marker per section.

## Mix targets

| | LUFS | Crest | Sub 20-60 | 60-120 | 120-400 | 400-2k | 2-6k | 6-16k |
|---|---|---|---|---|---|---|---|---|
| Reference (a quiet screen recording, mono) | -16.4 | 10.6 | -1.5 | -9.0 | -15.7 | -16.0 | -21.2 | -24.9 |
| Ours, beat 1 | -11.5 | 9.9 | -2.3 | -8.2 | -14.9 | -14.8 | -21.0 | -23.2 |
| Ours, beat 2 | -12.5 | 11.2 | -3.5 | -6.5 | -13.9 | -13.0 | -23.1 | -24.4 |

Bands are dB relative to the whole mix.

- Hook stems, LUFS: 808 -12.5, drums -16, all melody -18, lead alone -20, each bed layer -26 to -36 [ours]. The reference has drums 3 dB and melody 11 dB under the 808 [ref]. Six under is our lift for small speakers. Do not go above that.
- Set levels from solo renders, not by ear on the full mix: synth pads start 10 to 20 dB too loud [ours].
- Keep crest near 10 and do not push the limiter. Never low-cut the 808.
- Kick, 808 and clap in the centre. Choir, drone, inner line and bells spread. Width (side over mid) -17.5 [ours]. The reference is mono, so this is a guess.

## Check

1. Does the tempo tool give half the written tempo first or second, and is there no clap in one bar of four?
2. Does `bass` analysis show one note for most of every 8 bars, with silent steps between notes?
3. Does a key guess name the pedal note before the real key? It should.
4. Is the 808 pedal 30 to 60 cents under concert pitch, and the lead flat by the same amount?
5. Is 120 to 400 Hz of the solo 808 at least 20 dB under its sub?
6. Does the solo lead read back as the line you wrote, with a rest in every phrase?
7. Do renders with the flanger on and off differ only in the sweep bars?
8. Is the melody 5 to 11 dB under the 808 and the presence band between -20 and -24?

## Avoid

- 808 on every chord root, or 808 slides on every note. A raised 7th, a borrowed chord or a V7 pull. Both are pluggnb.
- Triplet lead cells, hat rolls, 32nds, constant 8th hats, a snare backbeat. A clicky kick, a distorted 808, a bright trap clap, a crash or riser on every section.
- One loud dry lead: the tune must stay inside the haze. Detuning only the melody: the 808 then beats against the chords.
- Copying the reference lines or the two examples here.
