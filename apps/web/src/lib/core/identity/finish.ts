import { spatial } from './spatial';

/** One optical model for the component, product compiler and SVG exports. */
export const finishes = {
  clear: {
    name: 'Liquid Glass · Clear',
    sky: '#FFFFFF',
    base: '#EDF7FF',
    ink: '#4F91BC',
    shade: '#427FA8',
    specular: '#7AC6E9',
    rim: '#C8E5F9',
    opacity: 0.97,
  },
  frost: {
    name: 'Liquid Glass · Frost',
    sky: '#FAFCFF',
    base: '#C6DAED',
    ink: '#496581',
    shade: '#354D6B',
    specular: '#9BAFC6',
    rim: '#7894AF',
    opacity: 0.91,
  },
  prism: {
    name: 'Liquid Glass · Prism',
    sky: '#E5EEFF',
    base: '#B2A7F9',
    ink: '#434D92',
    shade: '#39326F',
    specular: '#82D9EE',
    rim: '#8475CB',
    opacity: 0.77,
  },
};
export type Material = keyof typeof finishes;
export function isMaterial(value: unknown): value is Material {
  return typeof value === 'string' && Object.hasOwn(finishes, value);
}
export const materials = Object.keys(finishes).filter(isMaterial);
export function lightPosition(x: number, y: number) {
  const limit = (u: number) =>
    Number.isFinite(u) ? Math.max(-1, Math.min(1, u)) : 0;
  return {
    x: Math.round(spatial.travelX * limit(x)),
    y: Math.round(spatial.travelY * limit(y)),
  };
}
export function surface(id: string, material: Material, small = false) {
  const p = finishes[material];
  const rect = `width="100" height="100" rx="${spatial.radius}"`;
  if (small) return `<rect ${rect} fill="${p.sky}"/>`;
  // One silhouette owns the edge. No inset strokes or offset copies
  // of the letter: the only moving light is behind the solid ink.
  return `<defs>
  <linearGradient id="${id}-plate" x1="0" y1="0" x2="0" y2="1">
    <stop stop-color="${p.sky}"/><stop offset=".42" stop-color="${p.sky}"/><stop offset="1" stop-color="${p.base}"/>
  </linearGradient>
  <radialGradient id="${id}-pool" gradientUnits="userSpaceOnUse" cx="${spatial.lightX}" cy="${spatial.lightY}" r="72" data-rox-light="1">
    <stop stop-color="white" stop-opacity=".84"/><stop offset="1" stop-color="white" stop-opacity="0"/>
  </radialGradient></defs>
  <rect ${rect} fill="url(#${id}-plate)" fill-opacity="${p.opacity}"/>
  <rect ${rect} fill="url(#${id}-pool)"/>`;
}

/** Light follows only the active tile, never a window-level pointer listener. */
export function trackLight(svg: SVGSVGElement) {
  const media = window.matchMedia?.('(prefers-reduced-motion: reduce)');
  const layers = Array.from(
    svg.querySelectorAll<SVGGradientElement>('[data-rox-light]')
  );
  if (!layers.length || typeof requestAnimationFrame !== 'function') return;
  let x = 0,
    y = 0,
    tx = 0,
    ty = 0,
    request = 0;
  function paint() {
    for (const layer of layers) {
      const gain = Number(layer.dataset.roxLight);
      layer.setAttribute(
        'gradientTransform',
        `translate(${(x * gain).toFixed(2)} ${(y * gain).toFixed(2)})`
      );
    }
  }
  function draw() {
    request = 0;
    if (document.hidden || media?.matches) return reset();
    x += (tx - x) * 0.23;
    y += (ty - y) * 0.23;
    if (Math.abs(tx - x) + Math.abs(ty - y) > 0.08)
      request = requestAnimationFrame(draw);
    else {
      x = tx;
      y = ty;
    }
    paint();
  }
  function move(e?: PointerEvent) {
    if (media?.matches || document.hidden) return;
    if (e) {
      const b = svg.getBoundingClientRect();
      const p = lightPosition(
        ((e.clientX - b.left) * 2) / b.width - 1,
        ((e.clientY - b.top) * 2) / b.height - 1
      );
      tx = p.x;
      ty = p.y;
    } else {
      tx = ty = 0;
    }
    if (!request) request = requestAnimationFrame(draw);
  }
  function leave() {
    move();
  }
  function reset() {
    if (request) cancelAnimationFrame(request);
    request = x = y = tx = ty = 0;
    paint();
  }
  svg.addEventListener('pointermove', move);
  svg.addEventListener('pointerdown', move);
  svg.addEventListener('pointerleave', leave);
  svg.addEventListener('pointercancel', leave);
  svg.addEventListener('pointerup', leave);
  media?.addEventListener?.('change', reset);
  document.addEventListener('visibilitychange', reset);
  return () => {
    reset();
    svg.removeEventListener('pointermove', move);
    svg.removeEventListener('pointerdown', move);
    svg.removeEventListener('pointerleave', leave);
    svg.removeEventListener('pointercancel', leave);
    svg.removeEventListener('pointerup', leave);
    media?.removeEventListener?.('change', reset);
    document.removeEventListener('visibilitychange', reset);
  };
}
