import type { HTMLAttributes } from "astro/types";

export type SlipstreamProps = HTMLAttributes<"svg">;

export type SlipstreamNote = {
  d: string;
  color: string;
};

export type SlipstreamShape = {
  /** The whole ribbon, and the lanes shaded like a piano roll's black keys. */
  ribbon: string;
  shadedLanes: readonly string[];
  /** Grid lines: pitch lanes along the current and beat lines across it. */
  lanes: readonly string[];
  beats: readonly { d: string; bar: boolean }[];
  notes: readonly SlipstreamNote[];
};
