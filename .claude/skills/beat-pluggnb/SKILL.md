---
name: beat-pluggnb
description: Build an original pluggnb beat in FeatherDAW. Warm electric piano seventh and ninth chords with one borrowed chord, a hummable lead in triplet cells, a half-time clap in empty space and a long round 808 that walks into the next root. Use when asked for pluggnb, plugg n b, soulful plugg, r&b plugg, a Summrs, Autumn!, Kankan, Slump6s or Geam type beat, or a soft "borrowed chord" plugg beat with real harmony.
---

# Pluggnb beat

Hard numbers are tagged: [ref] measured or read from one reference (Geam's "soulful pluggnb, borrowed chords" tutorial, 140 BPM, C minor), [ours] from our two renders (138 BPM G minor, 146 BPM Ab major). Untagged lines are craft advice. Nobody has listened to our renders yet, so treat [ours] as "measured right", not "approved".

## Feel

Silky chords sit still while a small lead skips over them. The drums are half time with holes in them, so every clap lands in space. One chord in the loop uses a note from outside the key, and that note pulls the loop back to its start. The ache comes from that pull.

Three things break it:
1. No borrowed chord. Plain triads or a diatonic minor v give flat, generic plugg [ref, said by the producer].
2. Hats that fill steps 3 to 7. The hole before the clap is the bounce [ref].
3. Chords that jump. Voices must move by a tone or less with at least one note held [ref].

## Fixed

Steps are 16 per bar, counted from 0. A .33 or .67 step is a triplet position.

- Tempo is written at 130 to 150 and felt at half. One clap per bar on step 8, full velocity [ref].
- No swing. Hats sit within 5 ms of the straight grid [ref].
- Hats play steps 0, 2, 8, 10 and usually 12. Steps 3 to 7 stay empty in three bars of every four [ref].
- Snares are pickups around the bar line (steps 14, 0, 2), never a backbeat [ref].
- Chords are four-note close voicings of 7ths and 9ths between MIDI 52 and 70 [ref, ours].
- The loop is 4 bars and the chords never stop. Sections change by swapping the lead [ref].
- 808: long legato notes of 4 to 12 steps on the chord roots, mono, round, no slides. The last note walks by step into the first root [ref].
- Mixing is EQ plus reverb. No half-time plugin, no tape, no heavy distortion [ref].

## Choose

Pick a fresh combination every time. Do not reuse the two example beats in this file note for note, and do not repeat your last beat's key, loop and lead together.

| Decision | Options |
|---|---|
| Tempo | 130-136 slow and nocturnal, 137-142 middle, 143-150 sweet and bouncy |
| Key | any whose 808 roots land between C1 and G#1 (33 to 52 Hz) |
| Mode | natural minor, or the relative major for a sweeter beat |
| Borrowed chord | V7(#5) in minor, minor iv6/9 in major, bIImaj7, IV9 (Dorian), V7(b9) of iv |
| Progression | see Harmony: six loops, or build one with the recipe |
| Chord lengths in steps | 12 20 12 20, or 12 20 32, or 16 12 20 16, or four 16s with one change pushed to step 12 |
| Chord source | FM electric piano, sampled Rhodes, tine patch with chorus, soft glass keys |
| Hook lead | hollow square, clean electric guitar, soft flute, pizzicato |
| Verse lead | velvet or sine lead answering the clap, pizzicato groups, sine arp, flute |
| Kick | none, or 4 to 6 soft hits per 4 bars under 808 starts |
| Snare pickups | one per bar, the full 14 0 2 figure, or a two-hit 14 15 push |
| Roll | 4 to 6 triplet hat hits, 5 to 12 semitones down, in bar 2 or bar 4 |
| Drum-less opening | 1 to 2 bars at the start of each 16-bar section |

## Drums

Essential grid, 4 bars. `x` hit, `.` rest, `|` beat:

```
clap   ....|....|x...|....   every bar
hat    x.x.|....|x.x.|x...   then x.x.|....|x.x.|x.x.   (5 or 6 hits a bar)
snare  ....|....|....|..x.   then x.x.|....|....|....   (14, 0, 2 across the bar line)
```

Hat velocity is nearly flat, 85 to 95 percent, a little louder on steps 0 and 8 [ref]. The gaps do the work.

Variation cells. Use two or three per 4 bars and change the set between the A and B halves of a section:
1. One extra hat on step 6 or step 14.
2. Hat roll: 4 hits a third of a beat apart, pitched down, starting on step 10, 12 or 13.33 [ref for 10 and -6 semitones, ours for the others].
3. Rim run in the hole of one bar only: 3 or 4 hits from step 4 or 5.33, rising in velocity into the clap.
4. A second, dirtier snare well under the first on step 2 or 3 of alternate bars [ref].
5. One short vocal chant per 4 bars around step 11, with delay, or a high bell tick in a bar where the lead rests.

Fills and section moves: drop every drum from step 8 or 9 of a section's last bar; a snare climb in 16ths over the last half bar before the final hook; crash on each section start. Enter the kit on a clap, 1.5 bars into the section [ref].

Kick, if used: only under 808 note starts, plus at most one lone ghost hit. Keep it very low (channel volume 0.22 against a clap at 0.7) and duck the 808 a little (depth 0.35, release 110 ms) [ours].

## 808

Write these as scale degrees, then check the octave. Lengths in steps.

1. Walk with a leading tone (minor, V last): `1 (12) b6 (10) b6 (6) 5 (4, passing) | 4 (8) 4 up an octave (4) 5 (10) 5 (6) #7 (4)` back to 1 [ours]. The reference shape is `1 (12) b6 (8, 12, 6) b6 octave up (6) 5 (8, 6) #7 (4, 2)` [ref].
2. Falling line (major, iv last): `1 (10) 1 (4) 7 (2) | 6 (12) 4 (12) 4 up an octave (4) 4 (4) | 4 (8) b6 (4) 5 (4)` [ours].
3. Plain roots for verses: one note per chord, plus the final walking note only. Or split a long root so its second hit lands on the clap.

Rules: one octave pop per 4 bars at most. No rest longer than one step. Use a sample that lasts at least 1.5 s at C1 and falls about a semitone at its onset, because the soft "doom" start is part of the sound [ref]. Do not draw a note past the end of the loop.

## Harmony and melody

Loops as degrees. Voice every chord inside one octave and move each voice to the nearest note.

| Loop | Chords | Borrowed |
|---|---|---|
| A [ref] | i7, VImaj7, VImaj7, V7(#5) | raised 7 |
| B [ours] | i9, VImaj7, iv7, V7(#5), with #5 relaxing to 5 halfway through | raised 7 |
| C [ours] | Imaj9, vi9, IVmaj9, iv6/9 | b6 of the major key |
| D | i9, IV9, VImaj7, V7(#5) | natural 6 and raised 7 |
| E | i9, bIImaj7, V7(#5), VImaj7 | b2 and raised 7 |
| F | iv9, V7(#5), i9, I7(b9) | raised 7 and raised 3 |

Voicings that worked [ours]: in G minor, Bb D F A, Bb D Eb G, Bb C Eb G, Bb C D F# (Bb held all loop, top voice sinks). In Ab major, G Bb C Eb, G Ab C Eb, F Ab C Eb, Fb Ab Bb Eb (Eb held on top, bottom voice sinks by semitones).

Recipe: choose the chord the loop returns to. Put a chord with its leading tone, or a minor iv, right before it. Keep one note common to all four chords. Use one or two borrowed pitches, never three.

Playing the chords:
- Strum the chord on bar 1 and one other, low to high over about 35 ms, and leave the pushed chords unstrummed [ref]. In verses add single passing notes in 8ths where the lead rests [ref].
- Double with bells: full chord an octave up, or only the top two notes, 3 to 9 dB under the keys.

Writing the hook:
- Range of a sixth to an octave, just above the chords. Four or five pitches, mostly pentatonic.
- 2-bar idea, then an answer. Bars 3 and 4 repeat bars 1 and 2 with one change, such as a higher triplet. The 8-bar form ends open the first time and on the home note the second time.
- One triplet cell per 2 bars: three notes a third of a beat apart, landing on a longer note.
- Grace notes: half a step long, one scale tone below the target, at 70 percent velocity. 4 to 7 notes a bar, and a rest of 3 or more steps in every second bar.
- Play the borrowed note in the lead once, long, over its chord. Never over another chord. Paper test: write the contour in one line, and rewrite it if it reads as a scale run.
- Verse leads start near step 8: they answer the clap and leave the first half of the bar to the singer [ref].

## Sounds

| Role | FeatherDAW | Or search for |
|---|---|---|
| Keys | `Hex FM/Pluggnb Silk EP`, `Tines/Suitcase`, free `Rhodes Mark I.sfz` | FM tine piano, Rhodes with chorus |
| Bells | `Bellwood/Plugg Bells`, `Tri Osc/Glass Bell` | soft celesta, glass bell |
| Square lead | `Synth/Hollow Square`, cutoff 3200 Hz | hollow square, PWM lead |
| Guitar lead | free `Electric Guitar Clean.sfz` | clean neck-pickup electric |
| Soft leads | `Stack/Pluggnb Velvet Lead`, `Prism/Hollow Reed Flute`, `Prism/Halo Sine Lead` | flute, sine lead |
| Pluck and pad | `Atlas/Pizz Section`; `Xenology/Hazy Choir Pad`, `Prism/Lavender Air Pad` | pizzicato strings; airy choir pad |
| 808 | kit samples of 1.7 s or more, `Thump/Pluggnb Round 808` | long round sine 808, "Zay" 808 |
| Clap and hat | dark clap, or any clap with -6 dB above 4.5 kHz; short closed hat | low-passed plugg clap, tight trap hat |

Traps [ours]: `Atlas/Frost Music Box`, `Bellwood/Glock Sparkle` and `Atlas/Glass Pizz Pluck` sound an octave up. `Prism/Lavender Air Pad` sounds an octave down. Render one note of any lead and check its pitch. SFZ instruments need 9 to 15 dB of EQ gain. `set_channel` volume stops at 1.25, so raise quiet samples on the mixer track. Per-note `bend` does not reach samplers, so the 808 onset fall must be in the sample.

## Effects

Values from our renders [ours]:
- Keys: chorus (rate 0.6, depth 0.45, mix 0.4), tremolo in auto-pan mode (1/4, depth 0.35), plate at mix 0.22, EQ low cut 140 Hz and -2.5 dB at 300 Hz.
- Square lead: delay 1/8D (feedback 0.28, mix 0.13, ping-pong), reverb mix 0.14 with 1.6 s decay. Keep it nearly dry and centred [ref].
- Guitar lead: chorus mix 0.3, phaser mix 0.25, delay 1/8D at mix 0.18, reverb mix 0.22, low-pass 4.2 kHz, stereo separation -0.4.
- Tilt a bridge-pickup guitar before its effects: low shelf +6 dB at 650 Hz, -7 dB at 1.7 kHz (Q 0.6), -6 dB at 3.2 kHz, so the fundamental is the loudest partial. When the lead holds a borrowed note, take the note a semitone below it out of the chord, bells and pad (the b3 over a minor iv9 is a minor 9th against its 9) [ours].
- Bells: reverb mix 0.3 with 2.8 s decay, low cut 400 Hz. Clap: high shelf -6 dB at 4.5 kHz, a short room at mix 0.1.
- 808: soft clipper (input 5, threshold -9, output 2), low-pass 900 Hz, mono. Re-set its volume after changing the clip. Never put a low cut on it.
- Melody bus: one low-pass filter, automated shut for the intro and the break.

## Arrangement

Chords run throughout; 1:50 to 2:15 in total.

| Section | Bars | Content |
|---|---|---|
| Intro | 4 to 8 | filtered keys, a hint of the hook, riser |
| Hook 1 | 8 or 16 | hook lead, 808, kit enters on a clap 1.5 bars in |
| Verse | 16 | soft lead answers for 8 bars, a different counter part for the next 8, plain 808 first |
| Hook 2 | 8 | as hook 1 with drum set B |
| Break or switch | 8 | filter down, held 808 roots, clap or hats only, hook on bells or an octave down |
| Last hook | 16 | add pad, then bells doubling the hook and a harmony voice above it |
| Outro | 4 | keys and hook tail, one last chord on the home note |

One surprise per 8 bars: drums leave early, an octave pop, a rim run, a key-drop sound, a snare climb.

## Mix targets

| | LUFS | Crest | Width | 20-60 | 60-120 | 120-400 | 400-2k | 2-6k | 6-16k |
|---|---|---|---|---|---|---|---|---|---|
| [ref] | -8.2 | 7.9 | -15.2 | -2.2 | -7.6 | -11.4 | -12.6 | -16.6 | -16.5 |
| [ours] | -9.2 | 8.4 | -15 to -17 | -2.0 | -11 to -13 | -10 to -11 | -9 to -10 | -15.5 | -17 to -18 |

Stem order by loudness: 808 first, melody about 3 dB under it, drums lowest on average but with the clap as the highest peak [ref]. The kit entry adds about 3.5 LUFS [ref]. Width lives in the keys and bells; lead, 808 and kick stay centred. Master: soft clip with 2 dB drive, limiter with 4 dB gain, ceiling -1.2 dBFS [ours].

## Check

1. Does the tempo tool rank the written tempo and its half in the top two, with one clap per bar on step 8?
2. Are hat steps 3 to 7 empty in three bars of four?
3. Does the 808 read in key, in the 33 to 52 Hz octave, with no silent step inside the loop?
4. Does the borrowed note show in the chroma of its chord only?
5. Does the solo lead read back as written, at the octave you meant?
6. Is the last hook louder and fuller than the first?
7. Is the peak at or under -1 dBFS, and does the project reopen with no missing samples?

## Avoid

- Clap on 4 and 12, or hats in straight 8ths: that is trap or a club beat. Sliding or distorted 808s: rage or drill.
- Supersaws or wide detune: hyperpop. Swing on the grid or busy 16th hats: it reads as dnb or jerk at this tempo.
- A lead that fills every bar, a hook made of scale runs, or the borrowed note held over the home chord.
- Copying the tutorial's notes or these two example beats.
