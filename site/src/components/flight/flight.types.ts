export interface Point {
  x: number;
  y: number;
}

/** One note: a horizontal bar on a piano-roll row. */
export interface Bar {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Parts in paint order. Each one is a note of the icon before take-off. */
export type Part = "far" | "body" | "near";
export type Frame = Record<Part, Bar[]>;

export interface FlightLabels {
  land: string;
  fly: string;
}
