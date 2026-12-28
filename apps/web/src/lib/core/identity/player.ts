import { frame, initial, introMs, type MarkState, still } from './motion';

// Repeated loaders share one clock and one path calculation per state.
function createPlayer() {
  const active = new Map<SVGPathElement, { state: MarkState; start: number }>();
  const visible = new Set<SVGPathElement>();
  let request = 0;
  let last = -Infinity;
  const motion = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  function schedule() {
    if (!request && visible.size && !document.hidden && !motion?.matches)
      request = requestAnimationFrame(draw);
  }
  function draw(now: number) {
    request = 0;
    if (now - last >= 1000 / 45) {
      last = now;
      const paths = new Map<MarkState, string>();
      for (const path of visible) {
        const item = active.get(path);
        if (!item) continue;
        const { state, start } = item;
        const elapsed = Math.max(0, now - start);
        if (state === 'intro' && elapsed >= introMs) {
          path.setAttribute('d', initial);
          visible.delete(path);
          observer?.unobserve(path);
          continue;
        }
        let d = paths.get(state);
        if (!d) {
          d = frame(state, state === 'intro' ? elapsed : now);
          if (state !== 'intro') paths.set(state, d);
        }
        if (path.getAttribute('d') !== d) path.setAttribute('d', d);
      }
    }
    schedule();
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
  function resume() {
    if (request) cancelAnimationFrame(request);
    request = 0;
    if (motion?.matches) {
      for (const [path, { state }] of active)
        path.setAttribute('d', still(state));
    }
    schedule();
  }
  return (path: SVGPathElement, state: MarkState) => {
    if (!active.size) {
      motion?.addEventListener?.('change', resume);
      document.addEventListener('visibilitychange', resume);
    }
    active.set(path, { state, start: performance.now() });
    if (observer) observer.observe(path);
    else visible.add(path);
    schedule();
    return () => {
      active.delete(path);
      visible.delete(path);
      observer?.unobserve(path);
      if (!active.size) {
        motion?.removeEventListener?.('change', resume);
        document.removeEventListener('visibilitychange', resume);
        if (request) cancelAnimationFrame(request);
        request = 0;
      }
    };
  };
}
let player: ReturnType<typeof createPlayer> | undefined;
export function animateMark(path: SVGPathElement, state: MarkState) {
  path.setAttribute('d', still(state));
  if (
    state === 'idle' ||
    state === 'error' ||
    state === 'success' ||
    typeof requestAnimationFrame === 'undefined'
  )
    return;
  player ??= createPlayer();
  return player(path, state);
}
