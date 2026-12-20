import type { SoundTrack } from "./sounds.types";

export const sounds = {
  headline: "Bring your plugins, or start with what ships.",
  tracks: [
    {
      name: "Plugins",
      clips: ["CLAP", "VST3", "Audio Units on macOS"],
      text: "Found in the standard folders and scanned in a separate process, so a broken plugin cannot crash the scan.",
    },
    {
      name: "Instruments",
      clips: [
        "Stack, four oscillators",
        "Three-oscillator synth",
        "Kick and 808",
        "Drum synth",
        "FM synth",
        "Starter synth",
        "Sampler",
      ],
      text: "Every built-in instrument has factory presets. Save your own as .ospreset files.",
    },
    {
      name: "Effects",
      clips: [
        "7-band EQ",
        "Compressor",
        "Limiter",
        "Gate",
        "Filter",
        "Distortion",
        "Reverb",
        "Delay",
        "Chorus",
        "Flanger",
        "Phaser",
        "Stereo tool",
      ],
      text: "Ten slots on every mixer insert. The delay syncs to tempo and has a ping-pong mode.",
    },
    {
      name: "Packs",
      clips: [
        "Drums",
        "Tuned 808s",
        "Percussion",
        "FX",
        "Bass one-shots",
        "Synth one-shots",
        "Three 140 BPM loops",
      ],
      text: "Released under CC0 1.0. Add your own folders of WAV, AIFF, FLAC, MP3 and Ogg files next to them.",
    },
  ] satisfies SoundTrack[],
  limits: {
    title: "Plugin hosting is new",
    text: [
      "So far it is only tested on macOS, where plugin windows open. On Windows and Linux, only CLAP plugins with their own floating window open one. The rest get a generic knob editor.",
      "Plugins get stereo audio with no sidechain, and one that crashes while playing takes openstudio down with it.",
    ],
  },
};
