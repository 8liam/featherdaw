---
name: beat-rock
description: Build an original rock instrumental in FeatherDAW that sounds like a live band. Double-tracked power chords through an amp rig, acoustic drums with real fills, picked bass and a lead guitar hook. Use when asked for a rock beat, hard rock, metalcore, nu metal, pop punk, emo rock, alternative rock, grunge or "band" type beat, a guitar chug riff, or a rock instrumental for a singer or rapper.
---

# Rock beat

Hard numbers are tagged: [ref] measured or read from one reference (URANUS20's "How to make ROCK" tutorial, 140 BPM), [ours] from two of our renders (142 and 104 BPM). Anything untagged is craft advice.

## Feel

Four people in a room hitting the same accents. The guitar riff, the kick and the chord changes land together, the snare holds the back of the bar, and the cymbals fill the air above. Sections change because the players play differently.

Three things break it:
1. Fake guitar: one sample repeated, both sides identical, or a muted hit that is only a quieter open hit.
2. Trap parts: 808, sixteenth hats, claps. Use an acoustic kit with crash, open hat, toms and fills.
3. Every section at the same density. Verse needs gaps, chorus needs the wall.

## Fixed

Steps are 16 per bar, counted from 0.

- Straight sixteenths, no swing [ref].
- Rhythm guitar is power chords: root, fifth, octave [ref]. Mutes use root and fifth only.
- Two takes of every rhythm part, panned hard left and right: other samples, other timing, other cabinet [ours].
- Chord changes land on an open accent, often off the beat (eighth 4 or 6 of the bar), not always on beat 1 [ref].
- Kick starts 0 and 3, with a third and fourth hit from 6, 7, 10, 13. Snare on 4 and 12, or on 8 alone for half time [ref].
- Loud sections: crash on every quarter, open hat on every offbeat eighth [ref].
- Drop to half time somewhere, with the guitars in quarters [ref].
- Bass plays roots, mono, no slides, and follows the guitar accents [ref].

## Choose

Pick one per row. Do not reuse the last combination, and do not rebuild the examples that produced the numbers here.

| Decision | Options |
|---|---|
| Lane | hard rock, metalcore, pop punk, emo or alternative, grunge, post-hardcore |
| Tempo | 76 to 100 grunge or ballad, 100 to 125 alternative, 126 to 150 hard rock, 155 to 185 punk |
| Key | E, F, F#, D, D#, C# minor. Lowest root E2 or up to 4 semitones under it |
| Colour | natural minor, Phrygian (flat 2), Dorian (major IV), harmonic minor V before the chorus |
| Riff cell | see Riffs |
| Verse guitar | mute pedal, clean arpeggio, stop-time stabs, bass and drums alone |
| Chorus guitar | driving open chords, half-time quarters, open chords with a droned top string, octaves |
| Lead | single-note hook, octaves, harmonised thirds, call and answer with the singer's gaps |
| Drum lane | see Drums |
| Change-up | half-time breakdown, clean bridge, stop bar before the chorus, tom build, key-centre shift |
| Ending | riff stops on beat 2, last chord rings, clean guitar alone, slowdown by longer notes |
| Mood | angry, restless, hurt, defiant, tired |

## Guitar tone (do this first)

Render a 2-bar riff before you write a song. Ranked by our test against the reference guitar stem [ours]:

1. DI multisample (Atlas SFZ) with separate open and palm-mute patches, into the rig below. Best. Ours: `made/rock-guitar/DI Guitar Open A.sfz` and `B`, `Palm Mute A` and `B`. Otherwise search for "electric guitar DI", "clean bridge pickup", "palm mute", with round robins.
2. Any DI guitar SFZ in the same rig with an EQ cabinet. Close behind.
3. Stack saws in the rig: bands fit, but no string partials. Use only as a quiet layer.
4. Pre-distorted chord samples: fine for one-off hits. Mutes did not die away and one sample per note repeats like a machine.
5. Strand plucks: too thin, 11 dB off in the bands.

Rig on each rhythm track, in order [ours]:

| Slot | Settings, high gain | Settings, open-chord crunch |
|---|---|---|
| Equalizer | low cut 125 Hz, peak 800 Hz +4 Q 0.7, high shelf 5 kHz -4 | low cut 120, peak +3 |
| Distortion | Tube, Drive 20 to 22, Tone 9000, Output -6 | Drive 11.5 to 13 |
| Equalizer | low cut 95 Hz, peak 190 Hz -3 | same |
| Waveshaper | Velvet, Drive 8, Oversample 4x, Output -6 | Drive 3 |
| Convolver | cabinet impulse, Dry 0, Wet 1 (`set_effect_impulse`) | other cabinet |
| Equalizer | low cut 85, high cut 9500, Output trim | same |

- Set Atlas `Reverb Mix` to 0 before the rig. It loads at 0.15, and reverb into distortion is mush [ours].
- No impulse? Use an EQ cabinet: low cut 90, 400 Hz -4, 2800 Hz +4, 6500 Hz -9, high cut 4800 [ours].
- Give left and right different cabinets and 1 to 2 dB different gain.
- Write chords as separate notes into one rig, so they distort together.
- Making mutes from open DI notes: fade each frequency on its own. Time constant about 0.24 s at 100 Hz, falling to 0.05 s at 3 kHz. Aim for the 2 to 5 kHz range to drop about 16 dB in 130 ms [ours].
- Take A and B timing: random spread of about 1.3 ticks (24 ticks per step), chord strum 0.6 tick per string, velocity 90 to 106 percent, detune about 3 cents each way [ours].
- Lead: same rig, Drive 20 to 26, low cut 170 to 220 Hz, then delay (1/8D or 1/4, feedback 0.3, mix 0.2, feedback low-pass 3 kHz) and plate (1.5 to 2.2 s, mix 0.16 to 0.24) [ours].
- Lead bends: Atlas and Sampler ignore note `bend`. Automate Atlas `Layer 1 Tune`: scoop from -100 cents to 0 in under a sixteenth, vibrato 20 to 26 cents at 5 to 5.6 Hz, starting 0.26 s into the note [ours].
- Clean arpeggio: DI patch, light Tube drive 4, half-wet cabinet, chorus mix 0.28, dotted-eighth ping-pong delay, plate 2.4 s. Keep velocities inside one sample layer or random notes jump out [ours].

## Riffs

`O` open chord, `m` mute, `-` hold, `.` rest. Rhythm only: bring your own roots.

- Eighth chug with accents [ref]: `O-m-m-O-m-O-m-m-`
- Gallop: `O--mm-O-mmm-O---`
- Pedal with one stab: `m--mm-m-m-m-O---`
- Stop-time: `m--mm-O-........`
- 3+3+3+3+4: `O--O--O--O--mmmm`
- Breakdown: `O---..mm..m.mm..`
- Open wall: `O--O--O---O-m-O-`
- Half-time quarters [ref]: `O---O---O---O---`
- Strummed: `O---o-O-o-O-o-O-` (small `o` is an upstroke: softer, top strings first)

A riff needs one odd note (flat 2, 9, or a leap) and a different fourth bar. Check it against famous riffs: 0-3-5-6 shapes in minor are taken.

## Drums

Split one kit over tracks for kick, snare, hats, toms and cymbals. Use kits with velocity layers and round robins, such as MuldjordKit (CC BY 4.0: credit it). SFZ kits play quiet: add 8 to 10 dB with the EQ [ours].

- Drive [ref shape]: K `X..x..X...x.....` S `....X.......X...`
- Drive with ghosts: K `X..x..X......x..` S `....X..g....X..g`
- Half time: K `X.....X.........` S `........X......g`
- Verse pocket: K `X..xx.x...x.....` S `....X..g.g..X...` H `X.o.x.o.X.o.x.o.`
- Soft verse: K `o.....o...o.....`, cross stick on 12, light hats
- Open chorus: K `X.....x.X.x.....` S `....X.......X.g.`
- Tom build: floor tom on eighths, snare enters as ghosts, crescendo to unison hits

Fills, never the same one twice in a row: 4 sixteenths down the toms; snare on 4, 7, 10, 13; two bars of snare crescendo; flam plus toms; kick and snare unison on 0 and 6 then silence; eighth hits with the whole band.

Velocity: backbeat 1.0, crash 0.66 to 1.0 with beat 1 loudest, ghosts 0.3 to 0.42. Timing spread about 0.6 tick on kick and snare, 1 tick on hats [ours]. Layer a short kick (under 100 ms) and a snare with 200 Hz body under the live hits. Long 808-style kicks blurred the riff [ours].

## Bass

Electric bass SFZ, roots E1 to D#2 or so. Three shapes, as degrees: accents locked to the riff (`O--mm-O-m-O--mm-`); steady eighths under a build; verse walk 1 - b3 - 5 or 1 - 7 - 6 into the next chord. EQ low cut 35, shelf 95 Hz +4 to +7, 300 Hz -3; compressor 5:1 with 10 ms attack; grit Warm mix 0.3; width 0 [ours].

## Harmony and hook

Progressions (minor degrees): `i VII VI V`, `VI VII i III`, `iv VI i VII`, `i bII i VII`, `VI III VII i`, `iv III i V`. One or two chords per bar. Use major V for one bar only, before a return. For open shapes, hold one string (the 1 or the 5) over every chord.

Hook method:
1. Write the rhythm first, 2 bars, with one long note and one rest.
2. Put a leap of a fourth or more into the long note. Step down after it.
3. Repeat it, then change the ending. Peak once, in bar 6 or 7 of 8.
4. Start long notes on chord tones. Then say the contour in one line. If it reads as a scale run, start again.
5. Density 3 to 6 notes per bar in the hook. The reference ran 12 to 16 per bar, which leaves no room for a voice [ref].

Leave the lead out of the verses, or let it answer in the second half of the bar only.

## Arrangement

1:50 to 2:15. Intro 4 to 6, verse 8, pre or build 4, chorus 8, verse 2 (changed) 4 to 8, build 4, chorus 8, breakdown or bridge 8, last chorus 8 to 12, ending 2 to 4 bars. Change at least two of these in verse 2: drum pattern, riff rhythm, second guitar, bass movement. Last chorus gets something new: harmony lead, higher ending, tambourine, extra 4 bars. Pick scrape, cymbal swell or a stop bar leads into a chorus.

## Mix targets

| | Reference (with vocal) | Ours |
|---|---|---|
| LUFS | -7.8 | -9.0 and -9.7 |
| Crest | 11.2 | 10.6 and 11.6 |
| 20 to 60, 60 to 120, 120 to 400 Hz | -12.3, -6.1, -6.1 | about -15, -6.5, -5 |
| 400 to 2k, 2k to 6k, 6k to 16k Hz | -6.6, -10.1, -15.2 | about -6, -11, -18 |

- Chorus stems before the master: guitars level with drums or up to 2 dB under, bass 4 to 6 dB under the guitars, lead 1 to 3 dB under the guitars [ours].
- Drum bus: compressor 2.2 to 2.5:1 with 25 ms attack, grit Warm mix 0.3. Short room (0.7 to 1.1 s) fed mostly by snare and toms.
- Duck the guitar bus 12 to 14 percent from the snare. Ride the verse down on bass and drum bus too: guitar bus and softer hits moved the verse 0.8 dB, bass at 0.75x and drum bus at 0.84x made the chorus 4.3 dB louder than the verse [ours].
- Master: soft clip with drive under 1 dB, limiter gain under 1 dB, ceiling -1.2. More drive cost 4 dB of crest [ours].

## Check

1. Solo left and right rhythm guitar: do they differ in timing and tone, with correlation near 0?
2. Do four mutes in a row sound like four strokes, each dying before the next?
3. Is the guitar almost empty above 6 kHz, with the top end coming from cymbals?
4. Is the chorus clearly bigger than the verse (6 to 8 dB for quiet-verse songs, 2 to 3 dB plus more cymbals for hard rock)?
5. Can you hum the hook after two listens, and does it peak once?
6. Is every fill different from the one before it?
7. Does the project reopen with no missing samples and peak at or under -1 dBFS?

## Avoid

- 808s, claps, hat rolls: trap metal or rage.
- Major or minor triads under high gain: mud. Thirds belong in the lead or in crunch voicings.
- All open strums with no mutes at speed: punk wall, groove gone.
- Kick on every quarter: dance rock. Closed hats through the chorus with no crash: pop demo.
- Reverb on rhythm guitars and bass. Guitar fizz above 6 kHz.
- Copying a reference riff, lead or fill.
