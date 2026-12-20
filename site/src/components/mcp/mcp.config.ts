import type { SetupStep } from "./mcp.types";

export const mcpSection = {
  id: "mcp",
  headline: "Your AI client can work in the project too.",
  intro:
    "openstudio has its own MCP server. Claude Code, Claude Desktop or another MCP client can write notes, add channels with your samples, arrange clips, mix, automate and render.",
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
  more: "Read the MCP guide",
};

export const security = {
  title: "Local only",
  facts: [
    "The control socket is local only. There is no TCP listener and no network access in the control path.",
    "Sounds come only from your local library. Nothing is fetched from the network.",
    "No API keys, accounts or online sources.",
  ],
};
