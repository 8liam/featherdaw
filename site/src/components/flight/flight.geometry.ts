import {
  bar,
  body,
  iconNotes,
  iconRadius,
  stagger,
  timing,
  tones,
  view,
  wing,
} from "./flight.config";
import type { Bar, Frame, Part, Point } from "./flight.types";

type Span = [start: number, end: number];

/** Where a horizontal line at `y` is inside a polygon. */
function spans(polygon: Point[], y: number): Span[] {
  const hits = polygon
    .flatMap((a, i) => {
      const b = polygon[(i + 1) % polygon.length] ?? a;
      return a.y <= y !== b.y <= y
        ? [a.x + ((y - a.y) / (b.y - a.y)) * (b.x - a.x)]
        : [];
    })
    .sort((a, b) => a - b);
  return hits.flatMap((start, i): Span[] => {
    const end = hits[i + 1];
    return i % 2 === 0 && end !== undefined ? [[start, end]] : [];
  });
}

function cut(from: Span[], by: Span[]): Span[] {
  return by.reduce<Span[]>(
    (rest, [start, end]) =>
      rest.flatMap(([a, b]): Span[] => [
        [a, Math.min(b, start - bar.gap)],
        [Math.max(a, end + bar.gap), b],
      ]).filter(([a, b]) => b > a),
    from,
  );
}

function merge(list: Span[]): Span[] {
  return [...list]
    .sort(([a], [b]) => a - b)
    .reduce<Span[]>((done, [start, end]) => {
      const last = done.at(-1);
      if (last && start <= last[1] + bar.gap) last[1] = Math.max(last[1], end);
      else done.push([start, end]);
      return done;
    }, []);
}

/** Inner and outer halves of one wing at `phase` of the flap. */
function wingPanels(phase: number, side: { x: number; y: number }): Point[][] {
  const inner = wing.rest + wing.innerSwing * Math.sin(phase);
  const outer = inner + wing.outerSwing * Math.sin(phase - wing.lag);
  const joints = [
    { out: 0, up: 0 },
    { out: wing.inner * Math.cos(inner), up: wing.inner * Math.sin(inner) },
  ];
  joints.push({
    out: wing.inner * Math.cos(inner) + wing.outer * Math.cos(outer),
    up: wing.inner * Math.sin(inner) + wing.outer * Math.sin(outer),
  });
  const edge = joints.map(({ out, up }, i) => {
    const x = wing.shoulder.x + (wing.sweep[i] ?? 0) + out * side.x;
    const y = wing.shoulder.y - up + out * side.y;
    const chord = wing.chord[i] ?? 0;
    return { lead: { x, y }, trail: { x: x - chord, y: y + chord * 0.16 } };
  });
  return edge.slice(1).flatMap((end, i) => {
    const start = edge[i];
    return start ? [[start.lead, end.lead, end.trail, start.trail]] : [];
  });
}

/** One drawing of the flap. `index` wraps. */
export function flap(index: number): Frame {
  const phase = wing.start + (index / timing.flapFrames) * Math.PI * 2;
  const bob = Math.cos(phase) * wing.bob;
  const shapes: Record<Part, Point[][]> = {
    near: wingPanels(phase, wing.near),
    body: [body],
    far: wingPanels(phase, wing.far),
  };
  const frame: Frame = { near: [], body: [], far: [] };
  for (let row = 0; row < view.height; row++) {
    let covered: Span[] = [];
    for (const part of ["near", "body", "far"] as const) {
      const found = merge(
        shapes[part].flatMap((shape) => spans(shape, row + 0.5 - bob)),
      );
      const visible = cut(found, covered).filter(([a, b]) => b - a >= bar.min);
      frame[part].push(
        ...visible.map(([a, b]) => ({
          x: a,
          y: row + (1 - bar.height) / 2,
          width: b - a,
          height: bar.height,
        })),
      );
      covered = merge([...covered, ...visible]);
    }
  }
  return frame;
}

/**
 * Cuts notes into `count` tiles, widest note first. Tiles overlap their
 * neighbours by a corner, so together they still look like one note.
 */
function tiles(notes: Bar[], count: number): Bar[] {
  const overlap = 2 * iconRadius;
  const cuts = notes.map((note) => ({ note, columns: 1 }));
  const size = (cut: (typeof cuts)[number]) => cut.note.width / cut.columns;
  for (let left = count - notes.length; left > 0; left--)
    cuts.reduce((a, b) => (size(b) > size(a) ? b : a)).columns++;
  return cuts.flatMap((cut) =>
    Array.from({ length: cut.columns }, (_, column) => ({
      ...cut.note,
      x: cut.note.x + column * size(cut),
      width: size(cut) + (column < cut.columns - 1 ? overlap : 0),
    })),
  );
}

const clamp = (t: number) => Math.min(1, Math.max(0, t));
const smooth = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

/** The shape between the icon's notes (0) and `bird` (1). */
export function morph(progress: number, bird: Frame): Frame {
  const moved = (part: Part): Bar[] => {
    const ends = bird[part];
    const starts = tiles(iconNotes[part], ends.length);
    return starts.flatMap((from, i) => {
      // Where the icon has more notes than the bird has bars, some share one.
      const end = ends[Math.floor((i * ends.length) / starts.length)];
      if (!end) return [];
      const late = starts.length > 1 ? i / (starts.length - 1) : 0;
      const t = smooth(clamp(progress * (1 + stagger) - stagger * late));
      return {
        x: mix(from.x, end.x, t),
        y: mix(from.y, end.y, t),
        width: mix(from.width, end.width, t),
        height: mix(from.height, end.height, t),
      };
    });
  };
  return { near: moved("near"), body: moved("body"), far: moved("far") };
}

/** Corner radius at the same point of the morph. */
export function radius(progress: number): number {
  return round(mix(iconRadius, bar.radius, smooth(progress)));
}

/** Colour of `part` at the same point of the morph. */
export function tone(part: Part, progress: number): string {
  const { icon, bird } = tones[part];
  return `color-mix(in srgb, ${bird} ${round(smooth(progress) * 100)}%, ${icon})`;
}

const round = (value: number) => Number(value.toFixed(2));

/** Bars as path data. A stroke of twice `corner` adds the round corners back. */
export function path(bars: Bar[], corner: number = bar.radius): string {
  return bars
    .map(({ x, y, width, height }) => {
      const w = round(Math.max(0, width - 2 * corner));
      const h = round(Math.max(0, height - 2 * corner));
      return `M${round(x + corner)} ${round(y + corner)}h${w}v${h}h${-w}z`;
    })
    .join("");
}
