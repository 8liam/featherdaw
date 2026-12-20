import { labels, openPoses, parts, timing } from "./flight.config";
import { flap, morph, path, radius, tone } from "./flight.geometry";

/** Draws the icon, then flies the bird while `root` is on screen. */
export function startFlight(root: HTMLElement): void {
  const button = root.querySelector("button");
  if (!button || matchMedia("(prefers-reduced-motion: reduce)").matches) return;

  const paths = parts.flatMap((part) => {
    const element = root.querySelector<SVGPathElement>(
      `[data-part="${part}"]`,
    );
    return element ? [{ part, element }] : [];
  });
  const takeoffPose = openPoses[0] ?? 0;

  let flying = false;
  /** 0 is the icon, 1 is the bird. */
  let progress = 0;
  let pose = takeoffPose;
  let held = 0;
  let request = 0;
  let last = 0;
  let onScreen = false;
  let landedByHand = false;

  const draw = () => {
    const bird = flap(pose);
    const frame = progress < 1 ? morph(progress, bird) : bird;
    const corner = radius(progress);
    for (const { part, element } of paths) {
      element.setAttribute("d", path(frame[part], corner));
      element.setAttribute("stroke-width", String(corner * 2));
      element.style.color = tone(part, progress);
    }
  };

  const beat = (elapsed: number, holdMs: number) => {
    held += elapsed;
    if (held < holdMs) return;
    held %= holdMs;
    pose = (pose + 1) % timing.flapFrames;
    draw();
  };

  const advance = (elapsed: number) => {
    if (progress === 1 && flying) return beat(elapsed, timing.frameMs);
    if (progress === 1 && !openPoses.includes(pose))
      return beat(elapsed, timing.settleMs);
    held = 0;
    const change = elapsed / timing.morphMs;
    progress = flying
      ? Math.min(1, progress + change)
      : Math.max(0, progress - change);
    if (progress === 0) pose = takeoffPose;
    draw();
  };

  const tick = (now: number) => {
    // A long gap means the page was hidden: carry on, do not jump.
    advance(Math.min(now - last, timing.frameMs));
    last = now;
    const moving = flying || progress > 0;
    request = onScreen && moving ? requestAnimationFrame(tick) : 0;
  };
  const run = () => {
    if (request) return;
    last = performance.now();
    request = requestAnimationFrame(tick);
  };

  const go = (next: boolean) => {
    flying = next;
    root.dataset.flying = String(next);
    button.setAttribute("aria-label", next ? labels.land : labels.fly);
    run();
  };

  draw();
  root.dataset.flying = "false";
  button.setAttribute("aria-label", labels.fly);
  button.hidden = false;
  button.addEventListener("click", () => {
    landedByHand = flying;
    go(!flying);
  });

  new IntersectionObserver(
    ([entry]) => {
      onScreen = entry?.isIntersecting ?? false;
      if (!onScreen) return;
      if (flying || landedByHand) run();
      else go(true);
    },
    { threshold: timing.visible },
  ).observe(root);
}
