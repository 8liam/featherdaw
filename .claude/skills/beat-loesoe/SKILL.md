---
name: beat-loesoe
description: Make original atmospheric Loesoe × Ripsquad beats in FeatherDAW. Use for Loesoe beats, the Dusk or Afterglow sound, or requests for low reversed synths behind warm Rhodes melodies and sparse Ripsquad drums.
---

# Loesoe × Ripsquad

Use the approach from Stadium Ghost (Dusk) and Orbit Letter (Afterglow). These are listener-approved variations. The Loesoe tutorial was unavailable, so treat this as a hybrid.

The Rhodes carries the tune. The reversed synth adds movement underneath. The clean 808 and dry drums stay up front. When revising an existing beat whose drums the listener likes, preserve the drum and bass patterns, levels, samples and placements.

## Write the melody first

Work through FeatherDAW MCP. Start around 142–148 BPM, felt at half speed. Count 16 steps per bar from zero.

1. Write an eight-bar phrase in two halves. Give the first two bars a short motif you can hum. Repeat its opening in bar five, then change the peak and resolution. Leave rests for the delay.
2. Use one chord per bar. Let the bass supply the root. Keep common tones across the upper voices and move thirds, sevenths and ninths by small intervals. Break the lower Rhodes voicings into staggered pairs and single notes.
3. For a darker take, try a minor key, a delayed entrance and a falling answer over i–VI–VII–iv. For a more floating take, try a major key, a 3+3 pickup and a longer answer over IV–IV–V–iii. Vary the key, contour, rhythm and harmony for each new beat.
4. Play the lead forward on a warm Rhodes, mostly C4–C5 with occasional higher peaks. Start with 91% gate, dotted-eighth ping-pong delay at 21% wet, 32% feedback and a 1.8 kHz feedback low-pass. Try 4.1 seconds of wide, damped reverb at 32% wet.

## Put the reverse behind the lead

- Double the phrase one octave lower with a filtered saw and quiet vowel choir. Try Stack/Rage Supersaw or Prism/Shard Saw Pluck. Use a fast attack, about 750 ms decay and little sustain before reversal.
- For each desired swell spanning steps [a,b), write the source note at step 128 − b for b − a steps. Render three consecutive repeats with `render_wav`. Take the middle eight bars, then reverse the stereo frames in time. This preserves the tails and puts the swell endings on the intended grid.
- Band-limit the reversed part to roughly 145–1250 Hz. Start 8 dB RMS below the forward melody. If it still sounds high, solo the reverse and check its octave and harmonics before reducing the entire loop.
- For the chord bed, reverse long choir and soft saw chords separately. Low-pass around 1.75 kHz. Blend with quieter forward Rhodes arpeggios, gentle chorus and subtle tape drift. Keep the bass centered.
- Save source projects and loop WAVs in stable locations. Use `place_audio_clip` for each eight-bar pass (3072 ticks at 96 PPQ). Trim clips at section changes. Reprint tempo-dependent loops after BPM edits.

## Keep the drums dry

Use one clean, tuned mono Spinz-style 808 with self-cut and a short release. Skip the kick and distorted double. Combine held notes, a late entry and a short pickup. Leave roughly 11–15 of 64 steps silent per four bars.

Clap on step 8. Leave holes in eighth-note hats. Try a short roll once per four bars. Place a quiet dry snare on step 2 in selected bars. Answer with a contrasting snare near the end of bar four. Bring open hats in on hook downbeats and let them ring for about six steps. Keep the drum bus outside the melody effects.

## Arrange and check

Try four filtered intro bars, eight hook bars, sixteen verse bars and eight fuller hook bars. Pull the lead for the first half of the verse. Give a low, softened bell a separate eight-bar response, then leave two bars of space before the final hook. Thin the outro to the bed.

Render the hook with and without the reverse. The forward tune should remain easy to follow in both. Listen for low-mid masking, brittle bell attacks and 2–5 kHz jumps at transitions. Check mono compatibility and loop joins. Save the project and WAV, reopen the project, check for missing samples and compare a fresh render. Report measured checks separately from listening feedback.
