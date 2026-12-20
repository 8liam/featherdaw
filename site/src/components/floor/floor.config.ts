const width = 1400;
const height = 460;
const columns = 80;

export const floor = {
  width,
  height,
  /** Vertical piano-roll lines running from the horizon towards the viewer. */
  rays: Array.from({ length: columns + 1 }, (_, i) => ({
    top: width / 2 + (i - columns / 2) * 20,
    bottom: width / 2 + (i - columns / 2) * 175,
  })),
  rows: [0, 6, 14, 25, 40, 61, 90, 130, 186, 264, 373],
} as const;
