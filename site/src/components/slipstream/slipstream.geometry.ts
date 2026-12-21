import { slipstream } from "./slipstream.config";
import type { SlipstreamNote, SlipstreamShape } from "./slipstream.types";

const { width, flow } = slipstream;

/** Height of strand `j` at time `t` (0 to 1 across the width). */
function strandY(t: number, j: number): number {
  return flow.swell.reduce(
    (y, s) => y + s.amplitude * Math.sin(t * s.frequency + j * s.skew + s.phase),
    flow.centre + j * flow.spacing,
  );
}

function point(t: number, j: number): string {
  return `${(t * width).toFixed(1)} ${strandY(t, j).toFixed(1)}`;
}

function curve(samples: number, at: (u: number) => string): string {
  return Array.from(
    { length: samples + 1 },
    (_, k) => (k ? "L" : "M") + at(k / samples),
  ).join("");
}

/** A note cell bounded by two strands, so it squeezes where they converge. */
function cell(t0: number, t1: number, j0: number, j1: number, n: number): string {
  const top = Array.from({ length: n + 1 }, (_, k) => point(t0 + ((t1 - t0) * k) / n, j0));
  const bottom = top.map((_, k) => point(t0 + ((t1 - t0) * (n - k)) / n, j1));
  return `M${top.join("L")}L${bottom.join("L")}Z`;
}

/** Deterministic Park-Miller generator, so every build draws the same melody. */
function random(seed: number): () => number {
  let state = seed;
  return () => (state = (state * 16807) % 2147483647) / 2147483647;
}

export function slipstreamShape(): SlipstreamShape {
  const s = slipstream;
  const rand = random(s.seed);
  const lastStrand = s.strands - 1;
  const lanes: string[] = [];
  for (let j = 0; j < s.strands; j += s.perLane)
    lanes.push(curve(s.laneSamples, (u) => point(u, j)));
  const beats = Array.from({ length: s.steps + 1 }, (_, step) => ({
    d: curve(s.beatSamples, (u) => point(step / s.steps, u * lastStrand)),
    bar: step % s.stepsPerBar === 0,
  }));
  const notes: SlipstreamNote[] = [];
  const laneCount = Math.floor(lastStrand / s.perLane);
  for (let lane = 0; lane < laneCount; lane++) {
    const density =
      lane % s.melodyEvery === s.melodyOffset ? s.melodyDensity : s.restDensity;
    for (let step = 0; step < s.steps; ) {
      const end = Math.min(s.steps, step + 1 + Math.floor(rand() * s.maxNoteSteps));
      if (rand() < density) {
        const base = lane % s.darkLaneEvery ? s.colors.note : s.colors.darkNote;
        const color =
          rand() < s.accentChance
            ? s.colors.accents[rand() < s.amberShare ? 0 : 1]
            : base;
        notes.push({
          color,
          d: cell(
            (step + s.stepInset) / s.steps,
            (end - s.stepInset) / s.steps,
            lane * s.perLane + s.strandInset,
            (lane + 1) * s.perLane - s.strandInset,
            s.samplesPerStep * (end - step),
          ),
        });
      }
      step = end;
    }
  }
  const ribbon = cell(0, 1, 0, lastStrand, s.laneSamples);
  const shadedLanes = Array.from({ length: laneCount }, (_, lane) => lane)
    .filter((lane) =>
      s.blackKeys.some((key) => key === lane % s.octave),
    )
    .map((lane) =>
      cell(0, 1, lane * s.perLane, (lane + 1) * s.perLane, s.laneSamples),
    );
  return { ribbon, shadedLanes, lanes, beats, notes };
}
