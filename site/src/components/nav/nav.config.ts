import type { Link } from "./nav.types";

export const repo = "https://github.com/8liam/openstudio";
export const brand = "openstudio";
export const icon = "/icon.svg";
export const github = { label: "GitHub", href: repo };
export const download = { label: "Download", href: repo + "/releases" };
export const mcp = {
  label: "MCP",
  href: "#mcp",
};
export const docs = { label: "Docs", href: repo + "/tree/main/docs" };
export const links: Link[] = [
  { label: "Features", href: "#features" },
  mcp,
  docs,
  github,
];
