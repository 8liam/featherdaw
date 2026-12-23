---
name: beat-emoplugg
description: Build an original emoplugg beat in FeatherDAW. Half-time clap, sparse bouncy hats with rolls and triplets, a long clean 808, and a wall of sad washed-out chords under a simple hummable lead. Use when asked for emoplugg, emo plugg, sad plugg, a neohn, arid or karson type beat, a "starcrossed" or "it's over" feel, or a dreamy heartbreak plugg beat.
---

# Emoplugg beat

Hard numbers are tagged: [ref] measured or read from one reference (neohn's "it's over" tutorial, 129 BPM), [kit] from neohn's own MIDI files, [ours] from two of our renders. Anything untagged is craft advice.

## Feel

A slow, heavy head-nod under a blur of soft chords. The low end is one long clean sub, the drums leave gaps, and the lead is simple enough to hum on the way home. It is bittersweet, never evil and never cheerful.

Three things break it:
1. Clap on steps 4 and 12. That is normal-time trap. It belongs on step 8 only.
2. Hats running all bar. The bounce comes from lone hits, one fast burst and gaps.
3. Dry, thin melody or plain triads. Stack the layers and wash them.

## Fixed

Steps are 16 per bar, counted from 0.

- Tempo is written at 129 to 156 and felt at half [ref, kit].
- Clap: one hit per bar on step 8, full velocity [ref].
- Kick starts with every main 808 note and stays off step 8 [ref].
- 808: clean, no slides, no gaps, no overlaps, roots about 32 to 52 Hz, long notes held 2.3 s or more [ref, ours].
- Chords change late in every second bar (step 4 at 20 + 12) instead of on the bar line [ref].
- Chords are clusters with add9, sus, 7 or 11. Nothing melodic between the 808 and C4 [ref].
- Each melody track runs delay, then reverb, then EQ, in that order [ref]. Settings are below.
- No swing [ref].

## Choose

Pick a fresh mix each time. Do not reuse the examples in this file note for note, and do not repeat your last beat's key, loop and lead together.

| Decision | Options |
|---|---|
| Tempo | 129-134 heavy, 135-142 middle, 143-156 bouncy |
| Key | any whose 808 roots all land between C1 and G#1 |
| Centre | relative major (nostalgic), natural minor (sad), or never settling on either |
| Progression | see Harmony |
| Harmonic rhythm over 2 bars | 20 + 12, 22 + 10, 16 + 16, 24 + 8 |
| Chord source | nylon pluck, clean chorus guitar, suitcase e-piano, soft clav, harp |
| Lead sound | sine, soft saw, flute, ocarina, music box |
| Layers | 3 to 4 (lonely) or 5 to 6 (wall of sound) |
| Hat cell | A to F below |
| Counter snare | none, offbeat ghosts, triplet run |
| 808 shape | 1 to 4 below |
| Form | build, cold lead, or straight into the hook |
| Mood | late night, breakup, numb, hopeful but lying about it |

## Drums

`r` is a roll, `t` a triplet hit. Write these with exact ticks (24 per step, 384 per bar), not on the 16th grid.

| Cell | Hits | Source |
|---|---|---|
| A | 0, 6, four 32nds on 10 10.5 11 11.5 (velocity .3 to .62), triplets on 12 13.33 14.67 | [ref] |
| B turn | 0 1 2, 6 7, triplets on 13.33 14.67 | [ref] |
| C owner two-bar | bar 1: 0 2 6. Bar 2: 32nds on 0 0.5 1 1.5, then 2 4 6 8 10 | [kit] |
| D | 0, 3 (soft), 6, gap, triplets on 12 13.33 14.67 | [ours] |
| E pickup | 0 1 2, 6 7, four 32nds on 14 to 15.5 into the next bar | [ours] |
| F long roll | 0, 6, six 32nds from 9 to 11.5, velocity .25 to .8 | [ours] |

Build 4 bars from A, D, A, E or similar. Mark bar 4 or 8 with a turn cell. If the user has a hat MIDI file, load it with `import_midi` into the hat channel and pattern (`replace: true`).

Other parts, added and removed by section:
- Open hat on step 12, every bar or every second bar, about 3 steps long [ref].
- Snare run into the clap: six 16ths on steps 2 to 7 in every second bar [ref], or five from step 3, or triplets on 4 5.33 6.67 [ours]. Velocity rises.
- Counter snare: quiet offbeat ghosts on 2, 6, 10 or 14, never on 8. Every 8 bars, triplets plus four 64ths on step 12 [kit].
- Fills: cut hats and 808 for the last beat before a new section [ours], or drop clap and hats for 2 bars while the 808 keeps going [ref].

Velocity: humanise by about 4%. Keep first hits near full.

## 808

Follow the chord roots. Degrees below are for a loop of chords W X Y Z over 4 bars.

1. Plain: W for 20, X for 12, Y for 20, Z for 12.
2. Second-half lift: as 1, but split X into 6 + 6 with the second note an octave up [ref].
3. Re-hit: split W or Y into 14 + 6 or 10 + 10 on the same root.
4. Lead-in: shorten Z to 6 or 8 and end with a short octave jump or the next chord's neighbour.

Use shape 1 for bars 1 to 4 and a varied shape for bars 5 to 8. Set the channel to `mono: true`, `cut_itself: true`, note gate 100%, release about 40 ms.
Many plugg 808s last under 1 s. Pitching a sample up shortens it: a C1 sample needs 3.5 s to hold 2.3 s at G1. Check the level at 2.2 s.

## Harmony and melody

Progressions that fit. The first line of each group is safe to start from, then swap one chord.
- Major centre: IV V vi iii, or IV iii vi V, or ii V iii vi, or IV I ii vi.
- Minor centre: i v bVI iv, or bVI bVII i v, or iv i bVI v, or bVI v iv bIII.

Voicing: root at C4 to G4, a cluster of two or three stacked 2nds around G4 to C#5, a held top note. Keep shared notes still between chords. Example shape for a IV chord in A: D4 A4 C#5 E5 F#5.

Chord part: hold the root, re-strike the inner notes every 2 to 4 steps, and add a high three-note figure in every second bar. E-piano and pad hold plain blocks. Stop the pad 3 steps early at the end of the loop.

The hook, over 8 bars:
1. Bars 1-2, call: 5 to 7 notes, one repeated rhythm idea (3 3 4 2 6, or rest 4 then 2 4 2 4 6), one long note of 4 to 6 steps.
2. Bars 3-4, answer: same rhythm, different ending, last note held 7 steps, then a rest.
3. Bars 5-6: the call again, unchanged.
4. Bar 7 reaches the highest note of the beat. Bar 8 comes home or asks a question.

Rules: range about E5 to F#6. Long notes on the 5th, 7th or 9th of the chord, because the ache comes from there. Mostly steps, one jump of a 4th per phrase. At least one full beat of silence per 4 bars. Write the contour as scale degrees in one line. If it reads as a scale, rewrite it.
Loud notes are the long ones (.85 to 1.0). Pickups sit at .6 to .7.

## Sounds

| Role | FeatherDAW preset | If sampling, look for |
|---|---|---|
| Pluck chords | `Strand/Nylon Pluck`, `Hex FM/Harp Pluck` | nylon or clean electric guitar multisample |
| E-piano | `Tines/Suitcase` | Rhodes or suitcase |
| Pad | `Stack/Plugg Dream Pad` | soft "ooh" choir |
| Lead | `Tri Osc/Soft Sine Lead`, `Xenology/Plugg Soft Saw` | ocarina, flute |
| Bell rhythm | `Atlas/Ice Celeste`, `Hex FM/Crystal Box FM` | celeste, music box |
| Fast keys, far back | `Tines/Bell Keys` | bright e-piano |
| 808 | sampler | "long" or "xan" 808, clean, 3.5 s or more at C1 |
| Kick | sampler | short hard kick, .12 to .22 s, tuned to a note in the key |
| Clap, snares | sampler | short dry clap, tiny "rip" snares under .1 s |
| FX | sampler | woosh, airy riser, fairy chime, camera or breath sound |

## Effects

Values that worked in our renders [ours]. The reference never shows its own settings.

- Delay: `Sync` 1/8D (lead, plucks, bells) or 1/4 (pads), `Feedback` .35, `Mix` .22 to .3 (pads .12), `Feedback low-pass` 4200, `Feedback high-pass` 300, `Ping-pong` On.
- Reverb: `Mix` .24 for lead and plucks, .45 for pads, .55 for the buried fast keys. `Decay` 2800 to 5500, `Size` .7, `Damping` .55, `Predelay` 18, `Low damping` .5.
- EQ: low cut 200 (chords), 350 (lead), 500 (bells). High cut 5000 (pads), 9000 (pluck, sine). A soft saw lead needs a high cut near 3200 or it hides the hats.
- Melody bus: `dustdeck` with `Wow` .1 to .16, `Saturation` .15 to .2, then a `filter` low-pass to automate, 900 Hz in the intro, 1100 to 1500 in the break, 12000 or more in the hook. Bus volume near .67.
- 808: `soft_clipper` `Input` 2 to 3, `Threshold` -4, `Knee` 5. Track mono. Never use the low cut that `mix_analyze` suggests for it.
- Clap reverb `Mix` .1 to .16, `Decay` 700 to 1100. Hat reverb `Mix` .07. Low cut hats at 3000.
- Stock plucks read too clean. Compare the melody-only centroid (300 Hz to 8 kHz) with the reference stem, 674 Hz [ref]. A 5200 Hz high cut plus `doubler` (`Mix` .26, `Width` .3) took ours from 986 to 903 [ours]. Check the pluck's own level after: wetter effects cost it 5 dB. Do not layer a sine-like pluck in the lead's octave: the hook fell from +4.9 to -0.9 dB over the bed [ours].
- Master: high shelf 5000 Hz at -2.5 dB, `soft_clipper` `Input` 2, `limiter` `Gain` 3, `Ceiling` -1.2.

## Arrangement

54 to 68 bars, 1:35 to 2:10. Two forms that worked:
- Build: chords 4, add hats, pad and 808 4, hook 8, full hook 8, stripped 8 (no kick, no lead), verse 8, break 2, rebuild 2, last hook 16, outro 4.
- Cold lead: filtered lead and choir 4, verse without lead 8, hook 16, stripped block chords 8, break 2, last hook 16, outro 6.

The last hook must gain something: a counter line in the lead's rests, a harmony a 3rd or 4th below, or a bell doubling. Put a woosh half a bar before each change, a riser 2 bars before, a crash on the first bar. Name every channel, pattern and track, and set a marker per section.

## Mix targets

| Band, dB against the full signal | [ref] | [ours] |
|---|---|---|
| 20-60 Hz | -1.2 | -1.5 |
| 60-120 Hz | -9.7 | -10.4 to -10.9 |
| 120-400 Hz | -13.4 | -13.4 |
| 400-2k Hz | -15.5 | -9.5 to -10.1 |
| 2-6 kHz | -26.1 | -21 to -21.6 |
| 6-16 kHz | -30.2 | -26.6 to -28.3 |
| Crest | 7.5 | 7.9 to 8.6 |

Stay near -9.5 LUFS with peak at or below -1 dBFS [ours]. Below 5.9 dB crest the 808 is being squashed: turn its track down before touching the limiter. Mids above -8 dB are too bright. Below -13 dB the melody vanishes on small speakers.

## Check

1. Is there exactly one clap per bar, on step 8?
2. Can you see gaps between hat groups in a two-bar zoom?
3. Does the 808 still hold its level at 2.2 s, with the right root in every bar?
4. Is the lead 4 dB or more above the next loudest partial over 450 Hz in the hook?
5. Can you write the hook in one line of degrees, and does bar 8 differ from bar 4?
6. Does the last hook have something the first one lacks?
7. Does the project reopen with `missing_samples: []`?

## Avoid

- Clap on 4 and 12, or constant 8th or 16th hats: trap, or dnb at this tempo.
- 808 slides or heavy distortion: drill or rage.
- Lone bells over dark minor triads: classic plugg or dark trap.
- Swing on the drums: jersey or jerk.
- Happy plain major triads with a bouncy scale-run lead.
- A loud fast arpeggio. It should be felt when it leaves, not noticed while it plays.
- Copying the reference loop (Db Cm Fm Eb) or its melody.
