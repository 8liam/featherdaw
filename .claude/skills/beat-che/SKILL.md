---
name: beat-che
description: Build an original Che type beat in FeatherDAW (Atlanta rage, "Rest in Bass" and "Sayso Says" era). A sad or sweet ninth-chord synth bed is crushed and chopped by a time repeater, over a blown near-square 808 that holds long notes and replaces the kick, with one slow lead, hats that jump in pitch and single snare hits spread over many samples. Use when asked for a Che, adanmade, CXO, prettifun or "x prettifun" type beat, OsamaSon-adjacent rage, "blown out 808", "distorted rage", "glitchy rage" or "Tripeat" beat at 140 to 170 BPM felt half time.
---

# Che beat

Main source: the owner's tutorial video, "how to exactly make beats for Che" by adanmade (150 BPM), read frame by frame and measured. Articles and album reviews are background only. Where they disagree, the video wins.

Hard numbers are tagged: [ref] seen or measured in the video, [ours] from our two renders, [articles] from reviews, [guess] not backed. Untagged lines are craft advice. Nobody has listened to our renders yet, so [ours] values are measured, not approved by ear.

## Feel

Pretty music broken by effects. A wide, airy ninth chord chops itself into 3-step slices while one huge damaged 808 holds almost still under it. The lead is slow. Hats that leap over two octaves and small one-off snares supply the speed.

Three things break it:
1. Clean chords. The movement comes from the repeater, the crush and the width, not from a busy riff.
2. A polite or busy 808. It plays about four long notes in two bars and is as loud as everything above 300 Hz together [ref].
3. A normal trap kit: a kick under each 808, flat hats, one snare sample repeated.

## Fixed

Steps are 16 per bar, counted from 0.

- 150 BPM in the video, felt at 75, straight grid, no swing [ref]. One clap per bar on step 8 [ref].
- No kick [ref]. The 808 attack is the kick. A rave section with a real kick is the one exception we made [ours].
- Hats: plain 8ths at the root, plus a second line of single hits that jump between -9 and +19 semitones. Four or five of them are rolls of three 64ths (6 ticks apart). The line loops every 2 bars [ref for the idea and rolls].
- Snares and open hats: three snares, two open hats, one perc. Each plays only one to three hits in 2 bars, panned apart [ref for the count].
- 808: notes touch, no slides, mono, `cut_itself: true` [ref]. Two samples share one pattern and take turns by section: a short one that dies after about 8 steps and leaves a hole, and a long one that never stops [ref].
- Two chords in 2 bars. The change lands late, on step 12 of bar 1, not on the bar line [ref].
- The signature effect: a bar-long time repeater in which slices of 3 3 3 3 2 2 steps read the start of the bar again (Gross Beat "Tripeat"), with one or two slices left live [ref].
- Pads and drums hardly change. Sections are made by swapping the 808 sample and adding or removing the lead [ref].

## Choose

Pick a fresh mix every time. Do not repeat the examples or our two beats note for note.

| Decision | Options |
|---|---|
| Tempo | 140-147 heavy, 148-154 reference zone, 155-170 sugar rush [guess for the edges, 164 worked in ours] |
| Key | any where the 808 root sits on D1 to A#1. We used G# minor and B flat major |
| Mode and mood | natural minor (sad, reference), major (sweet and burnt), phrygian for one switch only |
| Chord pair | see Harmony |
| Change step | 10, 12 or 14 of bar 1 [12 is ref] |
| Bed | live wide saw pad, printed and charred supersaw sample, choir and pluck print, chopped vocal chord |
| Repeater slices | 3 3 3 3 2 2, 3 3 2 3 3 2, 3 3 2 3 3 2 with slice 4 live, 6 4 2 2 2 |
| Dirt type | sample-rate crush, bit crush, flanger, hard clip. Two at most per track |
| Lead | slow saw, off-beat chip square, siren (switch only), held rave saw |
| Hat line | write a new one, see Drums |
| Spread cell | A to E below |
| 808 rhythm | 1 to 5 below |
| 808 order | short sample first (reference), long first, or trade every 8 bars |
| Surprise | phrygian siren switch, four on the floor rave, half-speed ending, full stop with a game sound |

## Drums

Clap every bar: `........X.......`. No kick. Then choose one spread cell. Bars 3 and 4 repeat bars 1 and 2 unless noted.

| Cell | Bar 1 | Bar 2 | Source |
|---|---|---|---|
| A tail | snare A 12 14, snare C 2, open 1 on 10, open 2 on 0 4 | snare B 10, open 1 on 4; bar 4 adds perc 8 12 | [ref], do not copy as is |
| B early | snare A 6 14, snare C 3, open 1 on 10, open 2 on 0 4 | snare B 11, open 1 on 6; bar 4 adds perc 6 10 13 | [ours] |
| C pairs | snare B 4 7, open 1 on 12, open 2 on 2 | snare A 14, rim 2 5, open 1 on 0, open 2 on 10; bar 3 adds perc 12 | [ours] |
| D thin | clap and hats only, for verses | same | [ours] |
| E bounce | clap 4 and 12, open 2 on 0 10 | clap 4 and 12, snare A 6 9 | [ours], switch only |

Hat lines, as step over 2 bars, then semitones. `r` means a roll of three 64ths:
- 2 +12, 6 +5, 8 -7, 10 +14, 12 +7r, 14 -4, 17 +10, 20 -7r, 22 +3, 24 +14r, 26 +12r, 28 +5, 30 -4r [ours]
- 0 +12, 4 +7, 6 -5r, 10 +3, 12 +15, 14 +10r, 18 -9, 20 +7, 22 +19, 24 +12r, 25.5 +7, 28 -5, 30 +3r [ours]
- Recipe for a new one: 11 to 14 hits, half of them up by 3 to 15, a third down by 4 to 9, one extreme jump, never the same jump twice in a row, most rolls in the second bar.

Velocity: base 8ths .55 to .62, jumping hits .75 to .8, rolls rising 10% a hit [ours]. The video uses flat velocity [ref].

Fills, one per 8 bars at most: clap answer in bar 4 (`........X..x.x..` or `........X..x....`), a snare roll that replaces the last clap (`....x.x.xxxx2222`, 2 = two 32nds), a metal snare burst of 16ths for one bar before a drop, the repeater switched onto the hats for 4 to 8 bars, or no 808 in the last bar [ours].

## 808

Degrees are against the key. Numbers are lengths in steps, with every note held to the next.

1. Reference rhythm: 14, 6, 6, 6 on i, VI, VII, VII [ref]. Keep the rhythm if you like, change the degrees.
2. Walk down: i 14, VII 6, VI 6, VI 6. In bar 4 the last note goes up to VII [ours].
3. Major climb over 4 bars: IV 14, V 6 then 12, vi 14, I 6 then 8, V 4. New notes arrive 2 steps before the bar [ours].
4. Switch, phrygian: i 6, flat II 5, i 8, i 6, VII 3, VI 4 [ours].
5. Rave: steps 2 6 10 14, 1.7 steps long, one root per bar, only over a real kick [ours].
6. Own lengths: i 12, VII 10, VI 10, then i 12, VII 8, VI 8, low V 4 as a pickup [ours].

The hole comes from the short sample, not from the written notes. Check that sub level drops between notes in the "one" sections and never in the "two" sections.

Dirt chain, in this order. It won our three-way test with every pitch correct on a phone speaker (250 Hz high-pass) [ours]:
1. `soft_clipper` `Input` 14, `Threshold` -9, `Knee` 2, `Oversampling` 4x
2. `distortion` `Shape` Hard clip, `Drive` 14, `Tone` 9000, `Mix` .6, `Output` -3
3. `waveshaper` `Curve` Bite (rounder: Lean), `Drive` 10 to 14, `Output` -6
4. `eq` low shelf 65 Hz at -2 to -5, peak 320 Hz at -6 Q .9, wide peak 1000 to 1400 Hz at +2 to +5, high shelf 5000 at -6
Sampler `Attack` .5, `Release` 12.

A parallel 3-bit crusher smeared the pitch a little. A synth bass (Warp, Grit) over a clean sub read the wrong octave on a phone. In the video the dirt is already in the sample [ref], so with a pre-blown 808 halve the first two drives. The attack may start 2 semitones sharp and fall in 200 to 300 ms [ref].

## Harmony and melody

Chord pairs, first chord 10 to 14 steps, second for the rest of 2 bars:
- iv9 to i7/11 [ref]
- VI maj9 to i7/11 [ours]
- VI maj9 to v7, or VII add9 to i9
- Major: IV, V, vi, I at one bar each, as add9 or maj7 [ours]

Voicing: 4 or 5 notes. Root an octave or more below a close group between B3 and G#4. Hold two or three notes through both chords. Move the top note up once near step 24 of the loop [ref]. In the last loop of 4 bars, stop the pad at step 24 and answer with a three-note stab from another synth [ref].

Slow lead (reference type): 5 notes in 2 bars, 4 to 8 steps each, notes overlap or touch, `mono` with `porta` 60 ms. Start on the 5th or 3rd of the key. Make one leap of a sixth or more on an odd place such as step 6, then come home by steps. Bars 3 and 4 repeat the leap and end higher.
- Ours: 5, flat 3 above (step 6), 2 (step 12), flat 7 (step 20), 1. Answer: 5, flat 3, 4, 2, flat 3, high 5 [ours].

Fast hook (variation): 4 bars from one cell of 2-step notes that starts on step 2, not on 0. Bar 2 falls a seventh and holds. Bar 4 rests first, then plays the top note.
- Ours, major: 5 3 5 2, 1 2 / 5 3 5, low 6 / 5 3 5 2, 3 1 / rest, high 1, 5, 3 [ours].

Rules: 4 to 6 pitches in all, one leap that sticks. Bars 1 and 3 call, 2 and 4 answer. Write the hook as degrees in one line first. If it is a scale run, rewrite it. Only one fast thing at a time: a fast riff may join the slow lead in the last section.

## Sounds

| Role | FeatherDAW preset | If sampling, look for |
|---|---|---|
| Pad, clean layer | `Prism/Wide Saw Pad` | airy 4-voice wavetable pad, no reverb |
| Pad, broken layer (an octave up) | `Prism/Neon Riot Supersaw` | charred supersaw or dream-pop chord |
| Loop end stab | `Prism/Zap Supersaw` | short trance stab |
| Slow lead | `Synth/Bright Saw Lead` with `Stack/Rage Supersaw` under it | two detuned saws, 5 voices |
| Chip lead | `Synth/Square Chip Lead` with `Prism/Cartridge Square Lead` | game console square |
| Siren | `Xenology/Bit Siren Lead`, `porta` 90 ms | alarm, bent square |
| Rave kick | `Bass Drum/Hard Techno`, written at A#1. At C4 it sounds near 350 Hz [ours] | distorted club kick |
| 808 one, two | sampler | one that dies in 8 steps, one that rings 2 bars. Near-square, 3rd harmonic 6 to 13 dB under the root [ref] |
| Snares, open hats, perc | sampler | very different ones: rip snare, bright snare, rim, clock tick, camera shutter |

Printed bed: play the chords with a supersaw, choir and pluck 4 semitones low, render, speed up by 1.26, then clip, cut the sample rate to a third and reduce to about 90 levels. Cut into one sample per chord and play those through the repeater [ours].

## Effects

Values from our renders [ours].

- Repeater: `stutter` with `Length` 1 bar, `Trigger` Free, `Smooth` 3, `Mix` 1, and a custom time curve through `set_stutter_pattern`. For 3 3 3 3 2 2 with slices 3 and 5 live, points are pairs of place in the bar and read place, in sixteenths: 0-3 reads 0-3, 3-6 reads 0-3, 6-9 reads 6-9, 9-12 reads 0-3, 12-14 reads 12-14, 14-16 reads 0-2. Divide by 16. `Trigger` Bar goes off pitch in headless renders.
- Broken pad, in order: `crusher` `Bits` 7, `Rate` 9500, `Mix` .6; `distortion` Hard clip, `Drive` 12; `flanger` `Mix` .3; `eq` low cut 350, 420 Hz at -3, high shelf 7000 at +4; the repeater; `stereo` `Width` 1.5, `Mono below` 250.
- Clean pad: soft clip `Drive` 9, low cut 230, 350 Hz at -4. No reverb: he removes it [ref].
- Lead: crusher at `Mix` .35, hard clip `Drive` 12, low cut 300, 3600 Hz at -2, `delay` 1/8D `Feedback` .3 `Mix` .16, ping-pong on.
- Music bus stutter: one bar before a section, last half repeated as 16ths, then 32nds. `duck` from the 808 or drums, depth .3, release 80 to 90 ms.
- Clap and snares: soft clip `Drive` 6 to 8, low cut 250 to 350. Hats: low cut 2500 to 3000.
- Master: `soft_clipper` `Input` .5, `Threshold` -1.2, `Knee` 2; `limiter` `Gain` 0, `Ceiling` -1.1.

## Arrangement

The video: 80 bars. Pads 2, short 808 with drums 6, long 808 and lead 16, short 808 without lead 8, long and lead 16, short and lead 8, long and lead 16, no 808 for the last 8 [ref].
Ours: 76 to 82 bars, about 2:00. Filtered bed 2 to 4, short 808 6 to 8, hook 16, verse with short 808 and thin drums 8, break or build 2 to 4, surprise section 16, last hook 16 with one new part, cut-up or half-speed ending 2 to 8.
Change something every 4 or 8 bars. Give the end something new: a fast riff, a harmony, or the hook at half speed an octave down with the samples also an octave down. Set a marker per section and name channels, patterns and tracks.

## Mix targets

| | [ref] | [ours] |
|---|---|---|
| Crest, dB | 9.2 | 8.2 and 9.5 |
| Side against mid, dB | -11 | -10 and -11 |
| 20-60 / 60-120 / 120-400 Hz | -3.4 / -12 / -11.4 | -4.3 / -15 / -9.6 and -4.2 / -11 / -11 |
| 400-2k / 2-6k / 6-16k Hz | -6.9 / -13.2 / -10.3 | -5.5 / -12 / -14 and -6 / -12 / -13.6 |
| LUFS | not usable, playback was turned down | -6.6 and -8.1 |
| Peak, dBFS | not usable | -1.2 |

Our first top end was 3 to 4 dB darker than the video. Hat track +2.3 dB with a high shelf of +6 dB at 8 kHz brought 6-16 kHz to -11.6 without lifting 2.5 to 5 kHz [ours]. In our first hook the 808 sits near -11 dB RMS, the lead near -16 and the pads near -17.5 [ours]. The lead must be 2 to 5 dB above the pads between 500 Hz and 2.5 kHz. Keep 200 to 500 Hz for the 808's edge: low cuts on everything else, plus the 320 Hz scoop. Added layers push the last hook up, so check loudness per 8 bars.

## Check

1. Is there one clap per bar on step 8 outside the switch, and no kick outside a rave section?
2. Does a pitch tracker read every 808 note in key, also through a 250 Hz high-pass?
3. Does the sub leave holes in the short-808 sections and stay solid in the long ones?
4. Can you see the repeater slices on the bed's spectrogram, and do the chords change off the bar line or feel cut?
5. Is energy above 300 Hz within 3 dB of energy below 110 Hz in the hooks?
6. Can you write the hook in one line of degrees, with one leap and no more than 6 pitches?
7. Do the hats span at least 18 semitones, with no snare sample hitting more than 3 times in 2 bars?
8. Does the project reopen with `missing_samples: []` and peak at or under -1 dBFS?

## Avoid

- A kick under each 808 or many short 808 notes: trap, drill or jersey. Slides: drill.
- Clean wide supersaws without the repeater: EDM or older rage. Bells and a soft 808: plugg.
- Sirens, chip leads and rave drums from start to end. They come from reviews [articles], and the video neither shows nor rules them out. One section is enough unless asked.
- Reverb washes, and dirt that hides the pitch of the 808.
- A major loop whose 808 lands on I every 4 bars: it reads happy. End the loop on vi under the I chord (a minor seventh) and keep I as a passing note.
- Copying the video: iv9 to i7/11 with its 808 degrees, its hat jumps or cell A as written.
