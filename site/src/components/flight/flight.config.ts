import type { Bar, FlightLabels, Part, Point } from "./flight.types";

/** Drawing size, in piano-roll rows. */
export const view = { width: 38, height: 27 } as const;
export const parts = ["far", "body", "near"] as const satisfies Part[];

export const timing = {
  /** The flap is a 16-drawing loop, held like old film. */
  flapFrames: 16,
  frameMs: 80,
  /** Faster beats while the bird gets ready to land. */
  settleMs: 40,
  /** The change between icon and bird runs at the screen's frame rate. */
  morphMs: 1150,
  /** Share of the bird that must be on screen before it takes off. */
  visible: 0.6,
} as const;

/**
 * Drawings with the far wing above the body and the near wing below it, like
 * the icon's vanes and quill. The parts cross least on the way to these.
 * The bird takes off into the first one and lands from either.
 */
export const openPoses: readonly number[] = [6, 13];

/** How far the last bar of a note trails the first, as a share of the morph. */
export const stagger = 0.3;

export const bar = { height: 0.66, gap: 0.5, min: 1.2, radius: 0.16 } as const;

/** Corners of the icon's notes. They sharpen into `bar.radius` on the way. */
export const iconRadius = 0.33;

/** The feather of public/icon.svg, scaled from its pixels to this drawing. */
const scale = 3 / 56;
const iconOrigin = { x: 60, y: 60, left: 8.5, top: 3 };
const note = (row: number, start: number, end: number): Bar => ({
  x: iconOrigin.left + (start - iconOrigin.x) * scale,
  y: iconOrigin.top + (82 + row * 27 - iconOrigin.y) * scale,
  width: (end - start) * scale,
  height: 22 * scale,
});
/** The right vane opens the far wing, the left one the body, the quill the near wing. */
export const iconNotes: Record<Part, Bar[]> = {
  far: [
    note(0, 330, 374),
    note(1, 296, 384),
    note(2, 342, 386),
    note(3, 320, 384),
    note(4, 300, 378),
    note(5, 282, 368),
    note(6, 266, 356),
    note(7, 252, 340),
    note(8, 238, 320),
    note(9, 224, 298),
    note(10, 210, 264),
  ],
  body: [
    note(2, 258, 326),
    note(3, 228, 304),
    note(4, 206, 284),
    note(5, 188, 266),
    note(6, 200, 250),
    note(7, 160, 236),
    note(8, 150, 222),
    note(9, 146, 208),
    note(10, 152, 194),
    note(11, 164, 206),
  ],
  near: [note(12, 136, 178)],
};

/** Colour of each part in the icon, and as part of the bird. */
export const tones: Record<Part, { icon: string; bird: string }> = {
  far: { icon: "#f7f9fb", bird: "#7f8c99" },
  body: { icon: "#aab6c1", bird: "#b8c3cd" },
  near: { icon: "#ffbb72", bird: "#f1f4f7" },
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
  /** Phase of the first drawing: wings raised. */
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
