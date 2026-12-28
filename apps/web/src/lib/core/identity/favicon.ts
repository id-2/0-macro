import { finishes, type Material } from './finish';
import {
  frame,
  holdMs,
  ink,
  inkFor,
  introMs,
  type MarkState,
  pen,
  still,
  tile,
} from './motion';

// Some embedded engines can composite a PNG, but lack SVG path drawing.
// Reuse the installed artwork so that unread alerts survive that downgrade.
function badgeOnly(link: HTMLLinkElement, ctx: CanvasRenderingContext2D) {
  const src = link.href;
  const type = link.type;
  const image = new Image();
  let loaded = false;
  let color: string | undefined;
  function paint() {
    if (!color) {
      link.type = type;
      link.href = src;
    } else if (loaded) {
      ctx.clearRect(0, 0, 48, 48);
      ctx.drawImage(image, 0, 0, 48, 48);
      ctx.beginPath();
      ctx.arc(40, 8, 6, 0, 2 * Math.PI);
      ctx.lineWidth = 3;
      ctx.strokeStyle = tile;
      ctx.stroke();
      ctx.fillStyle = ink;
      ctx.fillStyle = color;
      ctx.fill();
      link.type = 'image/png';
      link.href = ctx.canvas.toDataURL();
    }
  }
  image.onload = () => {
    loaded = true;
    paint();
  };
  image.src = src;
  return {
    setMaterial(_material: Material) {
      /* PNG fallback retains the installed icon. */
    },
    setState(_state: MarkState) {
      // The static tab only tracks unread notifications.
    },
    setBadge(next: string | undefined) {
      color = next;
      paint();
    },
    dispose() {
      image.onload = null;
      color = undefined;
      paint();
    },
  };
}

/** Animate only the tab icon. Installed shortcuts and touch icons stay static. */
export function attachFavicon(link: HTMLLinkElement) {
  const src = link.href;
  const originalType = link.type;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 48;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  if (typeof Path2D !== 'function' || !ctx.roundRect)
    return badgeOnly(link, ctx);
  const motion = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  let timer: number | undefined;
  let material: Material = 'titanium';
  let state: MarkState = 'intro';
  let start = performance.now();
  let badge: string | undefined;
  let previous = '';
  function draw() {
    window.clearTimeout(timer);
    if (!ctx) return;
    const elapsed = performance.now() - start;
    if (state === 'intro' && (elapsed >= introMs || motion?.matches))
      state = 'idle';
    const moving =
      !document.hidden &&
      !motion?.matches &&
      (state === 'intro' || state === 'upload' || state === 'download');
    const d = moving ? frame(state, elapsed) : still(state);
    const stroke = state === 'error' ? inkFor(state) : finishes[material].ink;
    const paper = material === 'titanium' ? tile : finishes[material].sky;
    const key = d + paper + stroke + (badge ?? '');
    if (key !== previous) {
      previous = key;
      ctx.setTransform(0.48, 0, 0, 0.48, 0, 0);
      ctx.clearRect(0, 0, 100, 100);
      ctx.fillStyle = paper;
      ctx.beginPath();
      ctx.roundRect(0, 0, 100, 100, 20);
      ctx.fill();
      ctx.strokeStyle = stroke;
      ctx.lineWidth = pen;
      ctx.lineJoin = 'round';
      ctx.lineCap = 'round';
      ctx.stroke(new Path2D(d));
      if (badge) {
        ctx.beginPath();
        ctx.arc(84, 16, 13, 0, 2 * Math.PI);
        ctx.strokeStyle = paper;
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
    if (moving) {
      const delay =
        state === 'intro'
          ? Math.min(introMs - elapsed, Math.max(83, holdMs(state, elapsed)))
          : 125;
      timer = window.setTimeout(draw, Math.ceil(delay));
    }
  }
  document.addEventListener('visibilitychange', draw);
  motion?.addEventListener?.('change', draw);
  draw();
  return {
    setMaterial(next: Material) {
      if (material !== next) {
        material = next;
        draw();
      }
    },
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
