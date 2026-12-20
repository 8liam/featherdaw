import type { Link } from "./nav.types";

const repo = "https://github.com/8liam/openstudio";
export const brand = "openstudio";
export const icon = "/icon.svg";
export const github = { label: "GitHub", href: repo };
export const download = { label: "Download", href: repo + "/releases" };
export const mcp = {
  label: "MCP",
  href: repo + "#control-it-from-an-ai-client-mcp",
};
export const links: Link[] = [
  { label: "Features", href: repo + "#features" },
  mcp,
  { label: "Docs", href: repo + "/tree/main/docs" },
  github,
];
