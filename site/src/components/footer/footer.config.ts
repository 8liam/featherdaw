import { comparison, docs, github, mcpGuide, repo } from "../nav/nav.config";
import type { FooterContent } from "./footer.types";

export const footer: FooterContent = {
  links: [
    mcpGuide,
    comparison,
    github,
    { label: "Releases", href: repo + "/releases" },
    docs,
    { label: "MIT license", href: repo + "/blob/main/LICENSE" },
  ],
  legal: "Free and open source.",
  licenses: [
    { label: "Inter license", href: "/inter-license.txt" },
    { label: "Icon license", href: "/fontawesome-license.txt" },
  ],
};
