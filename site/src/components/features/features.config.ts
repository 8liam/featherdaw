import type { Feature } from "./features.types";

export const features = {
  id: "features",
  headline: "Four windows, one song.",
  intro:
    "Build patterns in the channel rack and the piano roll. Arrange them in the playlist. Finish in the mixer.",
};

export const rack: Feature = {
  title: "Channel rack",
  shortcut: "F6",
  text: "Click or drag across steps to turn them on, right-click to erase. Each channel has its own mute, pan, volume and mixer track.",
  alt: "The channel rack with drum, 808 and synth channels, their knobs and mixer tracks, and a 32-step kick pattern.",
};

export const pianoRoll: Feature = {
  title: "Piano roll",
  shortcut: "F7",
  text: "Draw, paint, slice and mute notes, or drag either end to change their length. Velocity lane, quantize and legato are built in.",
  alt: "The piano roll with a four-bar chord pattern for the Dusk Chords channel and its velocity lane.",
};
