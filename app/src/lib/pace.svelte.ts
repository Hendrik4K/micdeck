// One clock for everything that moves for as long as it is on screen. Each
// picture that changes makes the graphics card draw the whole window again, at
// up to 144 pictures per second where the monitor allows it. So all of it moves
// together, 30 times per second, and not at all while nobody can see it or
// while nothing moves.

/** Why nothing is drawn: "covered" also stands for minimized and hidden;
 *  "fullscreen" means another program fills a screen. */
export type Rest = "covered" | "fullscreen" | null;

const FRAME_MS = 1000 / 30;
/** Moves one thing on; `false` once it has come to rest. */
type Step = (now: number) => boolean;

const steps = new Set<Step>();
let timer = 0;
let raf = 0;
let due = 0;

let current = $state<Rest>(null);
export const pace = {
  get rest() {
    return current;
  },
  set rest(rest: Rest) {
    if (rest === current) return;
    current = rest;
    if (rest) {
      window.clearTimeout(timer);
      cancelAnimationFrame(raf);
      timer = raf = 0;
    } else schedule();
  },
};

function schedule() {
  if (current || timer || raf || !steps.size) return;
  timer = window.setTimeout(() => {
    timer = 0;
    raf = requestAnimationFrame(tick);
  }, due - performance.now());
}

function tick(now: number) {
  raf = 0;
  due = Math.max(due + FRAME_MS, now);
  for (const step of [...steps]) if (steps.has(step) && !step(now)) steps.delete(step);
  schedule();
}

/** Calls `step` with every picture until it returns `false`. Calling this again
 *  wakes it up. Steps limit the time since their last picture themselves, so
 *  they go on after a pause without a jump. */
export function animate(step: Step) {
  steps.add(step);
  schedule();
}

export function stopAnimating(step: Step) {
  steps.delete(step);
}

/** Endless CSS animations follow the same clock; short ones run by themselves. */
export function paceCssLoops() {
  const loops = new Map<Animation, number>();
  let last = 0;
  const step = (now: number) => {
    const dt = Math.min(100, now - last);
    last = now;
    for (const [loop, at] of loops) {
      // Its element is gone or no longer animated: setting the time would
      // bring the animation back.
      if (loop.currentTime === null) {
        loops.delete(loop);
        continue;
      }
      loop.currentTime = at + dt;
      loops.set(loop, at + dt);
    }
    return loops.size > 0;
  };
  const started = (e: AnimationEvent) => {
    for (const a of (e.target as Element).getAnimations({ subtree: true })) {
      if (loops.has(a) || a.effect?.getComputedTiming().iterations !== Infinity) continue;
      a.pause();
      if (!loops.size) last = performance.now();
      loops.set(a, Number(a.currentTime ?? 0));
    }
    if (loops.size) animate(step);
  };
  document.addEventListener("animationstart", started);
  return () => {
    document.removeEventListener("animationstart", started);
    stopAnimating(step);
  };
}
