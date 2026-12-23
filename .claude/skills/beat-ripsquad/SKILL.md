---
name: beat-ripsquad
description: Build an original ripsquad type beat in FeatherDAW. A calm, pretty, wide loop far behind one huge clean one-shot 808 that holds, jumps and falls, with true silence between its phrases, and tiny dry drums (half-time clap, two short "rip" snares that trade, plain 8th hats with holes, no kick). Use when asked for a ripsquad, rip squad, RIPSQUAD, Lucy, swag snare, rip snare, "calm 808 with pauses" or minimal pretty underground beat at 138 to 156 BPM felt half time.
---

# Ripsquad beat

Hard numbers are tagged: [ref] measured or read from one reference (mxrsee's "RIPSQUAD type beat" tutorial, 145 BPM), [kit] from the kit owner's `rip snare.mid`, [ours] from two of our renders. Anything untagged is craft advice. Nobody has listened to our renders yet, so [ours] values are measured, not approved by ear.

## Feel

A soft, romantic loop plays quietly in a wide room. In front of it stands one clean 808 that rings, dies, and leaves a hole nobody fills. The drums are a handful of dry clicks. "Less is always more" [ref].

Three things break it:
1. Filling the 808 gaps. No kick, no bass layer, no held 808 across them.
2. Busy drums: hat rolls, snare rolls, new patterns per section. The author draws a 64th hat roll only to say "don't".
3. A loud, bright or dry loop up front. It must sit behind the 808 and be wide.

## Fixed

Steps are 16 per bar, counted from 0.

- Written tempo 138 to 156, felt at half. One clap per bar on step 8, same velocity, from the first drum bar to the last [ref].
- No kick [ref]. The 808's own attack is the kick.
- Two short dry snares (about 50 ms, no tail) take turns: snare A in bars 1 to 3, snare B answers in bar 4, 1 to 3 dB louder [ref].
- Snare essentials: a hit on step 2, a 13-14 double at the end of bars 2 and 4, and one hit two steps before the 808 jump [ref].
- Hats: plain 8ths on even steps with 3 to 6 holes per 4 bars, one bar full, at most one flam (a second hit 0.71 step later) [ref].
- 808: clean mono one-shot, no slides. Few long notes, then a short high note (2 steps) that falls 9 semitones to the lowest note of the phrase [ref].
- The sub must stop. In the reference it is silent (below -59 dB) for 8 steps in bar 2 and 4 steps before the jump [ref]. Ours: 16 to 18 silent steps of 64 [ours].
- Drums and 808 repeat every 4 or 8 bars and never change. Lifts come only from adding layers: snares first, open hats second [ref].
- No swing, everything on the grid [ref]. Loop chain, in this order: widen, high-pass 150 Hz, low-pass 9 to 12 kHz, mid dip near 600 Hz, quiet delay [ref].

## Choose

Pick a fresh mix each time. Do not reuse the examples in this file note for note.

| Decision | Options |
|---|---|
| Tempo | 138-144 calm, 145-150 reference zone, 151-156 lighter |
| Key | one whose sit note lands on D1 to F#1 (see 808 for why) |
| Mood | forgiven, homesick, numb, 4 am drive, cold but pretty |
| Mode | major with IV as home (lush), natural minor (dreamy dark), dorian |
| Progression | see Harmony |
| Loop body | soft keys in broken chords, picked clean guitar, harp, music box, tape piano |
| Top line | flute, soft sine, whistle, wordless voice, bell |
| Snare cell | A to E below |
| Hat holes | which 3 to 6 8ths are missing, and where the one flam sits |
| 808 shape | 1 to 4 below |
| Jump | up 5 to 7 semitones on step 4, 6 or 10 of the last bar. The fall is always 8 to 12 |
| Second idea | new instrument from the downbeat, choir in half notes, loop an octave down, block chords |
| Form | loop alone first, or a 2-bar pickup, or everything at once |

## Drums

`T` is an 8th triplet (hits 4/3 step apart), `F` a flam of four 64ths inside one step. Write those with exact ticks (24 per step).

Snare cells, 4 bars each, steps listed per bar. A = snare A, B = snare B.

| Cell | Bar 1 | Bar 2 | Bar 3 | Bar 4 | Source |
|---|---|---|---|---|---|
| A reference | A 2 | A 2, 13 14 | A 2 | B 2 4, 13 14 | [ref] |
| B late jump | A 2 | A 2, 13 14 | A 2 | B 2 4, 13 14, with the 808 jump on step 6 | [ours] |
| C counter | A 2, 14 | A 2, 6 | A 2, 10, 14 | B 2, T on 4 5.33 6.67, F on 12, 14 | [kit, ours] |
| D breath | A 6, 14 | A 2, 10 | A 2, 6, 14 | B 2 4, T on 9.33 10.67, F on 12 falling, 14 | [kit, ours] |
| E extra | add one A hit on step 10 in bar 2 or 4 of any cell | | | | [ours] |

Cells A and B are the style at its plainest: nine hits in four bars. C and D are busier and come from the owner's MIDI. Use them for a second beat or a second half, never stacked on A.
Hat rows (x hit, f flam, l one semitone lower):
- `x.x.x.x.x...x.x.` / `f.x.x.x.x...x.x.` / `x.x.x.x.x.......` / `x.x.x.x.x.x.x.x.` [ref]
- `x.x.x.x.x.x...x.` / `x.x.x.x.x...f.x.` / `l.l.x.x.x.......` / `x.x.x.x.x.x.x.x.` [ours]
- `x.x.x...x.x.x.x.` / `x.x.x.x.x.....x.` / `x.x.x.x.x.x.....` / `f.x.x.x.x.x.l.l.` [ours]

Keep one long hat hole after the clap where the 808 is also silent. That bar is the "pause".

Open hats, last stage only: one on step 0 of every bar. Optional second, shorter one on step 4 of two or three bars [ref].
Fills: none. For a surprise, remove hats and clap for one bar, or cut the hats half a bar before a section [ours]. Velocity: flat, humanise 1 to 3% at most [ref].
Snare tuning: the reference snares matched the kit's files only at +132 cents. Write key +1 and `fine_pitch` 32 [ref].

## 808

Degrees are against the key. Lengths in steps. `cut_itself: true`, `mono: true`, Polyphony 1, Release 60 ms, written notes as long as the gap to the next one.

1. Reference shape: sit on steps 0 and 6 of bar 1 (rings into bar 2), up 2 on bar 3, jump +6 for 2 steps on bar 4 step 4, fall 9 and hit twice (steps 6 and 10) [ref].
2. Step down: IV on steps 0 and 10, iii on bar 3, vi for 2 steps on bar 4 step 6, I on steps 8 and 12 [ours].
3. Late fall: i on bar 1, VI from bar 2 step 4, VII on bar 3, iv for 2 steps on bar 4 step 10, VI on step 12 [ours].
4. Walk back: as 3, but in bar 8 jump on step 6, fall on step 8, and step up one note on step 12 [ours].

A sampler one-shot gets shorter when pitched up. `spinz`-type 808 (1.76 s at C1): 1.57 s at D1, 1.40 s at E1, 1.24 s at F#1, 1.05 s at A1 [ours]. Work out where each note dies and make sure a gap of 4 to 10 steps follows the long notes. If the gap is under 3 steps, shorten the written note.
The sample's attack is about a semitone sharp for 100 to 300 ms [ref]. A 2-step jump note reads a semitone high. That is the sound. An 808 with a deeper or slower pitch drop reads out of key on the jump: check with a pitch tracker [ours].
Tone: 3rd harmonic about 19 dB down, 2nd about 27 dB down [ref]. No clipper, no distortion.

## Harmony and melody

The 808 repeats every 4 bars, the loop every 8 with a changed last bar.

- Major, IV home: IV, V/IV, iii, vi to I. Or IV, iii, ii, V sus. Or I maj9, iii, IV, iv.
- Minor: i, VI (entering late on step 4), VII, iv. Or VI, VII, i, v. Or i, v, VI, iv add9. Last bar: swap to ii to V, or end on v with a short run up.

Voicings: 4 or 5 notes between F3 and A4, with a 7th or 9th on top. Nothing under 150 Hz. Keep one note common between neighbours.
Inner movement: about 4 to 5 onsets per bar, unevenly placed [ref]. Roll the chord upward by 5 ticks a note, then re-strike single inner voices on steps such as 6, 10, 12, 14. For guitar, pick 5 notes a bar on 0 3 6 10 12 and let them ring.

Hook, 8 bars:
1. One rhythm cell that returns in bars 1, 3, 5 and 7 (4 2 2 long from step 4, or 6 2 2 6 from the downbeat). Bars 2 and 4 answer with 2 or 3 notes and a rest of at least a beat.
2. One leap of a 4th or 5th per 2 bars. Not a scale run. Long notes on the 3rd, 5th, 7th or 9th of the chord.
3. Bar 5 or 7 reaches the top note. Bar 8 ends open.
Range about C5 to E6. Velocity .85 on long notes, .6 to .7 on passing ones. Write the hook as degrees in one line before building.

The second idea must contrast: if the hook starts off the beat and rises, start this one on the downbeat and let it fall.

## Sounds

| Role | FeatherDAW preset | If sampling, look for |
|---|---|---|
| Loop body | `Prism/Velvet Dream Keys`, `Prism/Wobble Tape Keys`, `Atlas/Velvet Tine EP` | soft e-piano, clean electric or nylon guitar multisample |
| Pad under | `Stack/Plugg Dream Pad`, `Atlas/Ghost Choir` (sounds an octave up) | "ooh" choir, slow strings |
| Top line (measure its pitch once) | `Atlas/Hollow Flute`, `Prism/Halo Sine Lead` | flute, whistle, wordless voice |
| Second idea | `Atlas/Frost Music Box` (sounds an octave up), choir "ooh" multisample | music box, celeste, choir |
| 808 | sampler | clean "spinz" type, 1.7 to 2 s at C1, fading, no distortion |
| Snares | sampler | "rip" or "swag" snares, 50 to 65 ms, centroid 4 to 5 kHz |
| Clap | sampler | snappy, 70 ms, 2 kHz |
| Hat | sampler | closed hat that is down 20 dB in 30 to 50 ms |
| Open hat | sampler | 0.4 s, wide |
| Vocal chop | sampler | one sung note, 1 to 2 s, in key, 2 to 6 single bars in the last stage |


## Effects

Values from our renders [ours] unless tagged.

- Loop bus, in order: `stereo` `Width` 1.5, `Mono below` 140. `eq` low cut 150, high cut 9000 to 11000, peak 600 Hz at -4 to -5 dB Q .7, high shelf 6000 at +1. `delay` `Sync` 1/4, `Feedback` .3, `Mix` .18 to .2, `Feedback low-pass` 3500, `Ping-pong` On. `dustdeck` `Wow` .12 to .2, `Stereo wobble` .2, `Saturation` .1. Then a `filter` low-pass: 700 to 900 Hz opening over the intro, 1400 to 1500 Hz across the drop-out, closing to 600 Hz in the outro.
- Make the bed pass for a record: play the chords broken on a recorded Rhodes, nylon or neck-toned guitar with one soft inner voice, render it 3 semitones up and 1.189 times faster, read it back slower, then add 5 cent drift, soft tape clip, 12 bit at half rate, an 8 kHz roll-off and dust. Loop the audio, keep the MIDI muted, and cut loop `Width` to 1.25 to 1.4. Stock pads alone read as a flat block [ours, script `work/ripsquad/bed.py`].
- Width 1.8 gave side louder than mid. At 1.5 the side sits 0 to 1.4 dB under mid, mono loss 0.3 to 0.4 dB. The reference solo loop reads 1 dB under [ref].
- Body: `reverb` `Mix` .22 to .3, `Decay` 2600 to 3200. Pad: `Mix` .35 to .4, `Decay` 4200 to 5000. Guitar: `chorus` `Rate` .6, `Depth` .35, `Mix` .35 first.
- Top line: `delay` 1/8D or 1/4, `Mix` .2, then `reverb` `Mix` .3, `Decay` 3000.
- Drums: no reverb, no delay [ref]. Pan snares 8% apart. 808: mono, no EQ, no low cut. Master: `limiter` `Gain` 0, `Ceiling` -1, no drive.

## Arrangement

60 to 70 bars, 1:35 to 1:50. The reference is 48 bars in three stages [ref]. Set a marker per section and name every channel, pattern and mixer track.

1. Loop alone, 2 to 4 bars (optional). Then stage 1, 8 bars: loop, 808, hats, clap, hook.
2. Stage 2, 16 bars: snares enter. Take the top line out for 8 bars to leave room for a voice.
3. Stage 3, 8 bars: open hats, top line back, vocal chops.
4. Second idea, 8 bars: new melody and texture over the same 808, no snares.
5. Drop-out, 2 bars: loop only, filtered, with snare B's last bar as the lead-in [ref for the lead-in].
6. Last hook, 16 bars: everything plus one new layer (harmony a 3rd under, an octave double, or the second idea's sound on top), and one bar without hats and clap. Outro, 4 bars: loop and one last 808 note.

## Mix targets

| | [ref] | [ours] |
|---|---|---|
| 808 RMS while sounding, below 110 Hz | -8 to -9 dB | -9.8 |
| Loop against the 808 | 21 to 29 dB under | 10 to 12 dB under, by request, for small speakers |
| 20-60 Hz against full signal | -0.4 | -0.9 to -1.0 |
| 120 Hz-2 kHz against full signal | -19 to -22 | -12 to -14 |
| Crest | 9.0 | 9.6 to 10.0 |
| Drum peaks above 600 Hz | clap -8, snare B -7 to -10, snare A -9 to -12, hats -10 to -12, open hats -9 to -10 | same |
| LUFS, peak | -14.5 (YouTube), -1.9 | -11.2 to -11.5, -1.0 |

Set the 808 first, near -3 dB peak solo. Then bring the loop up until it is 10 to 13 dB under (or deeper for a faithful mix). Check the loop level again in the last hook: added layers pushed ours to 8 dB under before we thinned them.

## Check

1. Is there one clap per bar on step 8 and no kick?
2. Does the sub band fall below -55 dB for at least 4 steps after each long 808 note?
3. Does a pitch tracker read every 808 note in key, with the jump and a fall of 8 to 12 semitones?
4. Are both snares under 80 ms, and does only snare B play the last bar of the cell?
5. Is the loop 10 dB or more under the 808 in every section, with its side level within 2 dB of its mid?
6. Is the hook 4 dB or more above the chord bed in its own band, and can you write it as degrees in one line?
7. Do the drum and 808 patterns stay the same while layers are added?
8. Does the project reopen with `missing_samples: []`?

## Avoid

- Clap on 4 and 12: normal-time trap. Swing or late snares: jerk.
- 32nd or 64th hat rolls, triplet hat bounces: emoplugg or trap.
- A kick, a sub layer or a longer 808 in the gaps. A distorted, clipped or sliding 808: rage or drill.
- Long, roomy or low snares, and snare rolls.
- A dense, loud wall of chords: emoplugg. Bells over dark triads: plugg.
- Copying the reference: its 808 notes (C, C, D, F#, A), its sampled loop, or its exact snare bars with its exact 808 rhythm.
