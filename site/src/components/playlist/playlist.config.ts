import type { Feature } from "../features/features.types";
import type { Theme } from "./playlist.types";

export const playlist: Feature = {
  title: "Playlist",
  shortcut: "F5",
  text: "Draw pattern clips, drop in audio and shape automation. Stretch a clip past its pattern and it repeats.",
  alt: "The playlist arranged into intro, verse and hook, with melody, chord, bass, drum, audio and automation clips.",
};

export const themes = {
  legend: "App theme",
  text: "Four themes ship with the app. Pick one here.",
  /** The first theme is selected by default. */
  options: [
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
    { id: "classic", label: "Classic" },
    { id: "lagoon", label: "Lagoon" },
  ] satisfies Theme[],
};
