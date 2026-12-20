import { labels, parts, timing } from "./flight.config";
import { flap, morph, path } from "./flight.geometry";
import type { Frame } from "./flight.types";

type Mode = "landed" | "rising" | "flying" | "landing";

/** Draws the icon, then flies the bird while `root` is on screen. */
export function startFlight(root: HTMLElement): void {
  const button = root.querySelector("button");
  if (!button || matchMedia("(prefers-reduced-motion: reduce)").matches) return;

  let mode: Mode = "landed";
  let step = 0;
  let wingbeat = 0;
  let request = 0;
  let last = 0;
  let onScreen = false;
  let grounded = false;

  const draw = (frame: Frame) => {
    for (const part of parts)
      root
        .querySelector(`[data-part="${part}"]`)
        ?.setAttribute("d", path(frame[part]));
  };

  const advance = () => {
    if (mode === "rising") {
      draw(morph(++step, flap(wingbeat)));
      if (step === timing.morphFrames) mode = "flying";
    } else if (mode === "flying") {
      wingbeat = (wingbeat + 1) % timing.flapFrames;
      draw(flap(wingbeat));
    } else if (mode === "landing") {
      draw(morph(--step, flap(wingbeat)));
      if (step === 0) {
        mode = "landed";
        wingbeat = 0;
      }
    }
  };

  const tick = (now: number) => {
    if (now - last >= timing.frameMs) {
      last = now;
      advance();
    }
    request = onScreen && mode !== "landed" ? requestAnimationFrame(tick) : 0;
  };
  const run = () => {
    if (!request) request = requestAnimationFrame(tick);
  };

  const go = (next: "rising" | "landing") => {
    mode = next;
    root.dataset.flying = String(next === "rising");
    button.setAttribute(
      "aria-label",
      next === "rising" ? labels.land : labels.fly,
    );
    run();
  };

  draw(morph(0, flap(0)));
  root.dataset.flying = "false";
  button.setAttribute("aria-label", labels.fly);
  button.hidden = false;
  button.addEventListener("click", () => {
    grounded = root.dataset.flying === "true";
    go(grounded ? "landing" : "rising");
  });

  new IntersectionObserver(
    ([entry]) => {
      onScreen = entry?.isIntersecting ?? false;
      if (!onScreen) return;
      if (mode === "landed" && !grounded) go("rising");
      else run();
    },
    { threshold: timing.visible },
  ).observe(root);
}
