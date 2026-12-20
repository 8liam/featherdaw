import type { Destination } from "./mcp-diagram.types";

/** Wire geometry, in units of the 1200x520 drawing. */
const view = { width: 1200, height: 520, bus: 270 } as const;
const toolRows = [
  { tool: "search_samples", y: 100, left: 13, join: 545 },
  { tool: "chord_progression", y: 168, left: 8.5, join: 505 },
  { tool: "write_drum_groove", y: 236, left: 4, join: 465 },
  { tool: "arrange_sections", y: 304, left: 4, join: 465 },
  { tool: "set_mixer_track", y: 372, left: 8.5, join: 505 },
  { tool: "render_wav", y: 440, left: 13, join: 545 },
];

export const diagram = {
  view,
  chip: "featherdaw-mcp",
  client: "Your AI client calls a tool",
  project: "The project changes",
  tools: toolRows.map(({ tool, y, left, join }) => {
    const rise = view.bus - y;
    return {
      tool,
      left: `${left}%`,
      top: `${(y / view.height) * 100}%`,
      wire: `M0 ${y}H${join - Math.abs(rise)}L${join} ${view.bus}H620`,
    };
  }),
  outputs: [150, 390].map(
    (y) => `M620 ${view.bus}H745L${745 + Math.abs(view.bus - y)} ${y}H1000`,
  ),
};

export const destinations: Destination[] = [
  {
    title: "Live",
    text: "Edits show up in the running app at once, and you can undo them there.",
    platforms: "macOS and Linux",
  },
  {
    title: "Headless",
    text: "With the app closed, it edits .osp files and renders WAV files without a window.",
    platforms: "macOS, Linux and Windows",
  },
];
