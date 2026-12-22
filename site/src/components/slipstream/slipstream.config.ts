export const slipstream = {
  width: 1400,
  height: 740,
  /** Strands across the ribbon; every `perLane` strands make one pitch lane. */
  strands: 69,
  perLane: 3,
  /** Sixteenth steps along the ribbon, and how many make a bar. */
  steps: 32,
  stepsPerBar: 4,
  /** Samples per curve, so warped edges stay smooth. */
  laneSamples: 300,
  beatSamples: 24,
  samplesPerStep: 6,
  /** Gaps inside each cell so notes read as separate tiles. */
  stepInset: 0.08,
  strandInset: 0.35,
  /** Every `melodyEvery` lane carries a melody; the rest stay mostly empty. */
  melodyEvery: 5,
  melodyOffset: 2,
  melodyDensity: 0.7,
  restDensity: 0.08,
  maxNoteSteps: 6,
  accentChance: 0.08,
  /** Share of accents drawn amber rather than mint. */
  amberShare: 0.5,
  seed: 133,
  /** The current: centre line, two sine swells, and strand spacing. */
  flow: {
    centre: 335,
    swell: [
      { amplitude: 124, frequency: 6.5, skew: 0.025, phase: -1 },
      { amplitude: 76, frequency: 10, skew: 0.012, phase: 0 },
    ],
    spacing: 1.78,
  },
  colors: {
    grid: "#396992",
    note: "#ffffff",
    ribbon: "#ffffff",
    shadedLane: "#396992",
    darkNote: "#396992",
    accents: ["#ffbb72", "#87dfc5"],
  },
  darkLaneEvery: 4,
  /** Lanes shaded like black keys, by position within each octave of 12. */
  blackKeys: [1, 3, 6, 8, 10],
  octave: 12,
  opacity: {
    lane: 0.18,
    barLane: 0.4,
    barLaneEvery: 12,
    beat: 0.12,
    bar: 0.3,
    note: 0.92,
    ribbon: 0.55,
    shadedLane: 0.12,
    outline: 0.35,
  },
} as const;
