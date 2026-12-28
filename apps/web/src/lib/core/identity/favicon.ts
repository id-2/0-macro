import { finishes, type Material } from './finish';
import {
  frame,
  holdMs,
  ink,
  inkFor,
  type MarkState,
  pen,
  still,
  tile,
} from './motion';
import { spatial } from './spatial';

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
  let material: Material = 'clear';
  let state: MarkState = 'idle';
  let badge: string | undefined;
  let previous = '';
  function draw() {
    window.clearTimeout(timer);
    if (!ctx) return;
    const elapsed = performance.now();
    const moving = !motion?.matches;
    const d = moving ? frame('idle', elapsed) : still('idle');
    const signal = state === 'success' || state === 'error' ||
      state === 'upload' || state === 'download' ? still(state) : '';
    const stroke = state === 'error' ? inkFor(state) : finishes[material].ink;
    const paper = finishes[material].sky;
    const key = d + signal + paper + stroke + (badge ?? '');
    if (key !== previous) {
      previous = key;
      ctx.setTransform(0.48, 0, 0, 0.48, 0, 0);
      ctx.clearRect(0, 0, 100, 100);
      ctx.fillStyle = paper;
      ctx.beginPath();
      ctx.roundRect(0, 0, 100, 100, spatial.radius);
      ctx.fill();
      ctx.strokeStyle = stroke;
      ctx.lineWidth = pen;
      ctx.lineJoin = 'round';
      ctx.lineCap = 'round';
      ctx.stroke(new Path2D(d));
      if (signal) {
        // The bottom-right signal and the unread dot never obscure one another.
        ctx.beginPath();
        ctx.arc(80, 80, 20, 0, 2 * Math.PI);
        ctx.fillStyle = stroke;
        ctx.lineWidth = 6;
        ctx.strokeStyle = paper;
        ctx.stroke();
        ctx.fill();
        ctx.setTransform(0.21, 0, 0, 0.21, 27.9, 27.9);
        ctx.lineWidth = 14;
        ctx.stroke(new Path2D(signal));
        ctx.setTransform(0.48, 0, 0, 0.48, 0, 0);
      }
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
    // The tab is still visible when its document is in the background.
    // Skip identical poses and let the browser throttle background timers.
    if (moving) {
      const delay = Math.max(document.hidden ? 250 : 66, holdMs('idle', elapsed));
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
