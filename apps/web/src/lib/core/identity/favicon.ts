import {
  frame,
  ink,
  introMs,
  type MarkState,
  pen,
  still,
  tile,
} from './motion';

/** Animate only the tab icon. Installed shortcuts and touch icons stay static. */
export function attachFavicon(link: HTMLLinkElement) {
  const src = link.href;
  const originalType = link.type;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 48;
  const ctx = typeof Path2D === 'function' ? canvas.getContext('2d') : null;
  if (!ctx || !ctx.roundRect) return;
  const motion = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  let timer: number | undefined;
  let state: MarkState = 'intro';
  let start = performance.now();
  let badge: string | undefined;
  let previous = '';
  function draw() {
    window.clearTimeout(timer);
    if (!ctx) return;
    const elapsed = performance.now() - start;
    if (state === 'intro' && elapsed >= introMs) state = 'idle';
    const moving =
      !document.hidden &&
      !motion?.matches &&
      (state === 'intro' || state === 'upload' || state === 'download');
    const d = moving ? frame(state, elapsed) : still(state);
    const key = d + (badge ?? '');
    if (key !== previous) {
      previous = key;
      ctx.setTransform(0.48, 0, 0, 0.48, 0, 0);
      ctx.clearRect(0, 0, 100, 100);
      ctx.fillStyle = tile;
      ctx.beginPath();
      ctx.roundRect(0, 0, 100, 100, 20);
      ctx.fill();
      ctx.strokeStyle = ink;
      ctx.lineWidth = pen;
      ctx.lineJoin = 'round';
      ctx.lineCap = 'round';
      ctx.stroke(new Path2D(d));
      if (badge) {
        ctx.beginPath();
        ctx.arc(84, 16, 13, 0, 2 * Math.PI);
        ctx.strokeStyle = tile;
        ctx.lineWidth = 6;
        ctx.stroke();
        ctx.fillStyle = ink;
        ctx.fillStyle = badge;
        ctx.fill();
      }
      link.type = 'image/png';
      link.href = canvas.toDataURL();
    }
    // A single, bounded intro. No timer for idle tabs or background transfers.
    if (moving) timer = window.setTimeout(draw, state === 'intro' ? 83 : 125);
  }
  document.addEventListener('visibilitychange', draw);
  motion?.addEventListener?.('change', draw);
  draw();
  return {
    setState(next: MarkState) {
      if (state === next) return;
      state = next;
      start = performance.now();
      draw();
    },
    setBadge(color: string | undefined) {
      badge = color;
      draw();
    },
    dispose() {
      window.clearTimeout(timer);
      document.removeEventListener('visibilitychange', draw);
      motion?.removeEventListener?.('change', draw);
      link.href = src;
      link.type = originalType;
    },
  };
}
