import type { Link } from "../nav/nav.types";

export interface GuideStep {
  title: string;
  text: string;
  link?: Link;
  /** Names the copy button. */
  name: string;
  command: string;
}

export interface ToolGroup {
  job: string;
  names: string[];
}
