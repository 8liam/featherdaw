import { repo } from "../nav/nav.config";
import type { SetupStep, ToolCall } from "./mcp.types";

export const mcpSection = {
  id: "mcp",
  headline: "Your AI client can work in the project too.",
  intro:
    "openstudio has its own MCP server. Claude Code, Claude Desktop or another MCP client can write notes, add channels with your samples, arrange clips, mix, automate and render.",
};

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

export const setup = {
  title: "Set it up",
  steps: [
    {
      title: "Build the server from a checkout of the repository.",
      name: "build",
      command: "cargo build --release -p studio-mcp",
    },
    {
      title: "Register it with Claude Code.",
      name: "register",
      command:
        "claude mcp add openstudio -- /path/to/openstudio/target/release/openstudio-mcp",
    },
  ] satisfies SetupStep[],
  note: "Add a sample folder in the openstudio browser before the first session. Paths outside your library folders are refused.",
  link: {
    label: "Claude Desktop setup",
    href: repo + "/blob/main/docs/mcp.md#build-and-register",
  },
};

export const security = {
  title: "Local only",
  facts: [
    "The control socket is local only. There is no TCP listener and no network access in the control path.",
    "Sounds come only from your local library. Nothing is fetched from the network.",
    "No API keys, accounts or online sources.",
  ],
};
