import type { FaqProps } from "../faq/faq.types";
import { mcpGuide, repo } from "../nav/nav.config";
import type { PageSeo } from "../seo/seo.types";
import type { GuideStep, ToolGroup } from "./mcp-guide.types";

export const page: PageSeo = {
  path: mcpGuide.href,
  title: "DAW MCP server: make music with Claude in openstudio",
  description:
    "Connect Claude Code, Claude Desktop or another MCP client to a free, open-source DAW. Setup steps, the tools it can call, and its limits.",
};

export const intro = {
  headline: "An MCP server for a whole DAW.",
  description:
    "openstudio-mcp lets an AI client edit an openstudio project. Ask for a groove, and it can write the drums and bass, arrange the clips, mix them and render a WAV. You keep an ordinary project you can edit by hand.",
  source: "Full MCP docs",
  sourceHref: repo + "/blob/main/docs/mcp.md",
};

export const setup = {
  title: "Set it up",
  intro:
    "The server is built from source, so you need Git and a Rust toolchain.",
  steps: [
    {
      title: "Get the code and build the server",
      text: "The finished program is target/release/openstudio-mcp.",
      link: {
        label: "Build requirements",
        href: repo + "/blob/main/docs/development.md",
      },
      name: "build",
      command: `git clone ${repo}.git\ncd openstudio\ncargo build --release -p studio-mcp`,
    },
    {
      title: "Connect Claude Code",
      text: "Use the full path to your checkout.",
      name: "Claude Code",
      command:
        "claude mcp add openstudio -- /path/to/openstudio/target/release/openstudio-mcp",
    },
    {
      title: "Or connect Claude Desktop",
      text: "Add this to claude_desktop_config.json. Other MCP clients that start a local server over stdio need the same path.",
      name: "Claude Desktop",
      command: `{
  "mcpServers": {
    "openstudio": {
      "command": "/path/to/openstudio/target/release/openstudio-mcp"
    }
  }
}`,
    },
  ] satisfies GuideStep[],
  library: {
    title: "Add your sounds",
    text: "Add a sample folder in the openstudio browser before the first session. The server refuses samples from outside your library folders.",
  },
};

/** Grouped from the tool table in docs/mcp.md. */
export const tools = {
  title: "What it can do",
  intro: "A few of the tools in each group.",
  head: ["Job", "Tools"],
  groups: [
    {
      job: "Find samples by name, type, tempo or key",
      names: ["search_samples", "analyze_folder"],
    },
    {
      job: "Draft chords, basslines, drums and melodies",
      names: ["chord_progression", "bassline", "drum_groove", "motif"],
    },
    {
      job: "Add channels and write notes",
      names: ["add_sampler_channel", "write_notes", "set_steps"],
    },
    {
      job: "Arrange the song",
      names: ["song_plan", "arrange_sections", "place_pattern_clips"],
    },
    {
      job: "Mix and automate",
      names: ["set_mixer_track", "add_effect", "create_automation"],
    },
    {
      job: "Compare with a reference song",
      names: ["analyze_reference", "compare_to_reference"],
    },
    {
      job: "Render and export",
      names: ["render_wav", "render_stems", "export_midi"],
    },
  ] satisfies ToolGroup[],
};

export const example = {
  title: "An example request",
  intro: "Shortened from the session in the docs.",
};

export const modes = {
  title: "With the app open, or without it",
  items: [
    {
      title: "Live",
      text: "With openstudio running on macOS or Linux, edits show up in the app at once. You can undo them there.",
    },
    {
      title: "Headless",
      text: "With the app closed, the server edits .osp project files and renders audio without a window. On Windows it always works this way.",
    },
  ],
};

export const questions: FaqProps = {
  headline: "Before you connect it",
  questions: [
    {
      question: "Does it generate audio with AI?",
      answer:
        "No. It writes notes, places your samples and sets up the project's instruments and effects. Sounds come from your local library and the built-in instruments.",
    },
    {
      question: "Do I need an API key?",
      answer:
        "The server needs no API key or account. Your AI client has its own account and terms.",
    },
    {
      question: "Does my project leave my computer?",
      answer:
        "The server has no network access in its control path and talks to your AI client on your computer. The client may send what it reads, such as track names and notes, to its AI provider.",
    },
    {
      question: "Can it record me playing?",
      answer:
        "No. It can set up recording and manage takes, but live recording needs a person and audio hardware.",
    },
    {
      question: "Can it use my plugins?",
      answer:
        "Yes, once openstudio has scanned them. Plugin hosting is new and only tested on macOS, and a plugin that crashes can take the server or the app down with it.",
    },
  ],
};
