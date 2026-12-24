import type { Link } from "./nav.types";

export const repo = "https://github.com/8liam/featherdaw";
export const brand = "FeatherDAW";
export const icon = "/icon.svg";
export const github = { label: "GitHub", href: repo };
export const download = { label: "Download", href: "/#download" };
export const mcp = {
  label: "MCP",
  href: "/#mcp",
};
export const mcpGuide = { label: "MCP guide", href: "/mcp/" };
export const comparison = {
  label: "FL Studio alternative",
  href: "/fl-studio-alternative/",
};
export const docs = { label: "Docs", href: repo + "/tree/main/docs" };
export const links: Link[] = [
  { label: "Features", href: "/#features" },
  { label: "Plugins", href: "/plugins/" },
  mcp,
  docs,
  github,
];
