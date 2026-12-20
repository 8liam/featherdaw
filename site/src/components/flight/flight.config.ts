import type { Bar, FlightLabels, Part, Point } from "./flight.types";

/** Drawing size, in piano-roll rows. */
export const view = { width: 38, height: 27 } as const;
export const parts = ["far", "body", "near"] as const satisfies Part[];

export const timing = {
  /** Drawings per flap, and per change between icon and bird. */
  flapFrames: 16,
  morphFrames: 12,
  frameMs: 80,
  /** Share of the bird that must be on screen before it takes off. */
  visible: 0.6,
} as const;

export const bar = { height: 0.66, gap: 0.5, min: 1.2, radius: 0.16 } as const;

/** The icon's three notes, on the same 7x7 grid, in rows of this drawing. */
const cell = 3;
const iconOrigin = { x: 8.5, y: 3 };
const note = (column: number, row: number, cells: number): Bar => ({
  x: iconOrigin.x + column * cell,
  y: iconOrigin.y + row * cell,
  width: cells * cell,
  height: cell,
});
export const iconNotes: Record<Part, Bar> = {
  near: note(4, 1, 2),
  body: note(2, 3, 3),
  far: note(1, 5, 2),
};

/** Side view of a crane flying right: beak, back, trailing legs, belly. */
export const body: Point[] = [
  { x: 37, y: 12.3 },
  { x: 34.2, y: 11 },
  { x: 32.2, y: 10.7 },
  { x: 30.8, y: 11.4 },
  { x: 29.6, y: 13 },
  { x: 27.4, y: 14 },
  { x: 24.5, y: 13.7 },
  { x: 20, y: 13.3 },
  { x: 15, y: 14 },
  { x: 10.5, y: 15.2 },
  { x: 2, y: 16.4 },
  { x: 2, y: 17.45 },
  { x: 10.5, y: 17.1 },
  { x: 14.5, y: 17.8 },
  { x: 19, y: 18.4 },
  { x: 23.5, y: 18 },
  { x: 27, y: 16.4 },
  { x: 30.4, y: 15 },
  { x: 32, y: 13.2 },
  { x: 33.8, y: 12.9 },
];

export const wing = {
  shoulder: { x: 24.6, y: 14.8 },
  /** Leading edge and chord at shoulder, elbow and tip. */
  chord: [9.5, 8, 1.6],
  sweep: [0, 1.4, -5.5],
  inner: 6,
  outer: 8,
  rest: 0.22,
  /** Wings start raised, so the icon's notes rise into them. */
  start: 1.5,
  innerSwing: 0.62,
  outerSwing: 0.6,
  lag: 1.15,
  /** How far one row of span shifts the wing on screen, seen from above. */
  near: { x: -0.3, y: 0.42 },
  far: { x: 0.4, y: -0.36 },
  bob: 0.6,
} as const;

export const labels: FlightLabels = {
  land: "Land the bird",
  fly: "Let the bird fly",
};
