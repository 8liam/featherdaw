import { repo } from "../nav/nav.config";
import type { ToolCall } from "./tool-session.types";

/** Copied from "Example session" in docs/mcp.md, with the lookup steps left out. */
export const session = {
  request: "a dark 4-bar house groove",
  title: "One request, from tempo to WAV",
  calls: [
    { tool: "genre_profile", args: '{"genre": "house"}' },
    { tool: "set_tempo", args: '{"bpm": 124}' },
    {
      tool: "chord_progression",
      args: '{"key": {"root": "A", "scale": "minor"}, "vibe": "dark", "genre": "house"}',
    },
    { tool: "bassline", args: '{"chords": <chords>, "genre": "house"}' },
    { tool: "add_sampler_channel", args: '{"sample": "<kick path>"}' },
    { tool: "create_pattern", args: '{"name": "Groove", "length_steps": 64}' },
    {
      tool: "write_drum_groove",
      args: '{"pattern": 5, "genre": "house", "steps": 64, "channels": [{"lane": "kick", "channel": 6}]}',
    },
    {
      tool: "write_notes",
      args: '{"pattern": 5, "channel": 7, "notes": <bassline notes>}',
    },
    { tool: "render_wav", args: '{"path": "/Users/me/Music/groove.wav"}' },
  ] satisfies ToolCall[],
  link: {
    label: "Full session and tool list",
    href: repo + "/blob/main/docs/mcp.md#example-session",
  },
};
