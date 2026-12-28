import { type Flow, flowFrame, presets, type Step } from './flow';
import {
  frame,
  holdMs,
  initial,
  introMs,
  type MarkState,
  still,
} from './motion';

// Repeated loaders share one clock and one path calculation per state.
function createPlayer() {
  const active = new Map<
    SVGPathElement,
    { state: MarkState; start: number; flow?: Flow }
  >();
  const visible = new Set<SVGPathElement>();
  const motion = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  let request: number | undefined;
  let wake: number | undefined;
  let lastSlot = -1;

  function schedule(delay = 0) {
    if (wake !== undefined) {
      window.clearTimeout(wake);
      wake = undefined;
    }
    if (!visible.size || document.hidden || motion?.matches) {
      if (request !== undefined) cancelAnimationFrame(request);
      request = undefined;
      lastSlot = -1;
    } else if (delay > 1000 / 60) {
      wake = window.setTimeout(schedule, delay);
    } else {
      request ??= requestAnimationFrame(draw);
    }
  }

  function draw(now: number) {
    request = undefined;
    // Use the display timestamp. Waiting 22 ms after each paint capped a
    // 60 Hz display at 30 fps, and 120 Hz at 40 fps.
    const slot = Math.round((now * 60) / 1000);
    if (slot === lastSlot) return schedule();
    lastSlot = slot;
    const paths = new Map<MarkState, string>();
    const flows = new Map<Step[], ReturnType<typeof flowFrame>>();
    let delay = Infinity;
    for (const path of visible) {
      const item = active.get(path);
      if (!item) continue;
      const { state, start, flow } = item;
      const ms = state === 'intro' ? Math.max(0, now - start) : now;
      if (state === 'intro' && ms >= introMs) {
        path.setAttribute('d', initial);
        remove(path);
        continue;
      }
      if (state === 'loading' || state === 'sync') {
        const steps =
          state === 'sync' ? presets.Bubble : (flow?.steps ?? presets.Play);
        const sample = flows.get(steps) ?? flowFrame(steps, ms);
        flows.set(steps, sample);
        if (path.getAttribute('d') !== sample.path)
          path.setAttribute('d', sample.path);
        delay = Math.min(delay, Math.max(0, sample.delay));
        continue;
      }
      let d = paths.get(state);
      if (!d) {
        d = frame(state, ms);
        if (state !== 'intro') paths.set(state, d);
        if (delay > 0) delay = Math.min(delay, holdMs(state, ms));
      }
      if (path.getAttribute('d') !== d) path.setAttribute('d', d);
    }
    // Sleep only when every visible contour is holding its pose.
    schedule(delay > 0 ? now + delay - performance.now() : 0);
  }

  const observer =
    typeof IntersectionObserver === 'undefined'
      ? undefined
      : new IntersectionObserver((entries) => {
          for (const entry of entries) {
            if (
              !(entry.target instanceof SVGPathElement) ||
              !active.has(entry.target)
            )
              continue;
            if (entry.isIntersecting) visible.add(entry.target);
            else visible.delete(entry.target);
          }
          schedule();
        });

  function remove(path: SVGPathElement) {
    if (!active.delete(path)) return;
    visible.delete(path);
    observer?.unobserve(path);
    if (!visible.size) schedule();
    if (!active.size) {
      motion?.removeEventListener?.('change', resume);
      document.removeEventListener('visibilitychange', resume);
      player = undefined;
    }
  }

  function resume() {
    if (motion?.matches) {
      for (const [path, { state }] of active) {
        path.setAttribute('d', still(state));
        if (state === 'intro') remove(path);
      }
    }
    schedule();
  }

  return (path: SVGPathElement, state: MarkState, flow?: Flow) => {
    if (state === 'intro' && motion?.matches) return;
    if (!active.size) {
      motion?.addEventListener?.('change', resume);
      document.addEventListener('visibilitychange', resume);
    }
    active.set(path, { state, flow, start: performance.now() });
    if (observer) observer.observe(path);
    else visible.add(path);
    schedule();
    return () => remove(path);
  };
}
let player: ReturnType<typeof createPlayer> | undefined;
export function animateMark(
  path: SVGPathElement,
  state: MarkState,
  flow?: Flow
) {
  path.setAttribute('d', still(state));
  if (
    state === 'idle' ||
    state === 'error' ||
    state === 'success' ||
    typeof requestAnimationFrame === 'undefined'
  )
    return;
  player ??= createPlayer();
  return player(path, state, flow);
}
