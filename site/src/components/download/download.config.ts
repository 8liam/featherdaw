import { repo } from "../nav/nav.config";
import type { Installer, Platform } from "./download.types";

export const downloadSection = {
  id: "download",
  headline: "Get FeatherDAW.",
  alpha:
    "This is alpha software. Expect bugs, and keep copies of anything you care about.",
  limits: {
    label: "Read the known limitations",
    href: repo + "#known-limitations",
  },
  archives: {
    text: "Prefer an archive?",
    label: "Releases page",
    href: repo + "/releases",
  },
  firstLaunch: "First launch",
};

export const installers: Installer[] = [
  {
    title: "macOS and Linux",
    name: "macOS and Linux install",
    command:
      "curl -fsSL https://raw.githubusercontent.com/8liam/featherdaw/main/install.sh | sh",
  },
  {
    title: "Windows, in PowerShell",
    name: "Windows install",
    command:
      "irm https://raw.githubusercontent.com/8liam/featherdaw/main/install.ps1 | iex",
  },
];

export const platforms: Platform[] = [
  {
    name: "macOS",
    target: "Apple Silicon",
    firstLaunch:
      "The app is ad-hoc signed, so Gatekeeper may block it the first time. Right-click the app and choose Open.",
  },
  {
    name: "Windows",
    target: "x64",
    firstLaunch:
      'If SmartScreen warns you, click "More info", then "Run anyway".',
  },
  {
    name: "Linux",
    target: "x64, Ubuntu 24.04 or compatible",
    firstLaunch:
      "You need a Wayland or X11 session, a working GPU driver and a few runtime libraries. Put ~/.local/bin on your PATH.",
  },
];
