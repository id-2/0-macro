/** One optical model for the component, product compiler and SVG exports. */
export const finishes = {
  titanium: {
    name: 'Titanium',
    sky: '#EEF7FF',
    base: '#BEDBF0',
    ink: '#486780',
    shade: '#324F68',
    specular: '#89A2B5',
    rim: '#7196B2',
    opacity: 1,
  },
  clear: {
    name: 'Liquid Glass · Clear',
    sky: '#E7FAFF',
    base: '#8CC6F3',
    ink: '#215982',
    shade: '#194365',
    specular: '#7AC6E9',
    rim: '#538DB8',
    opacity: 0.52,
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
  return { x: Math.round(36 * limit(x)), y: Math.round(34 * limit(y)) };
}
export function surface(id: string, material: Material, small = false) {
  const p = finishes[material];
  const glass = material !== 'titanium';
  const url = (part: string) => 'url(#' + id + '-' + part + ')';
  const rect = 'x=".65" y=".65" width="98.7" height="98.7" rx="21.2"';
  if (small)
    return `<rect width="100" height="100" rx="21" fill="${p.sky}" stroke="${p.rim}" stroke-width="2"/>`;
  const bevel = glass
    ? `<linearGradient id="${id}-edge" x1=".16" y1="0" x2=".82" y2="1">
    <stop stop-color="white"/><stop offset=".16" stop-color="#fff" stop-opacity=".54"/><stop offset=".38" stop-color="${p.rim}" stop-opacity=".63"/><stop offset=".56" stop-color="white"/><stop offset=".8" stop-color="${p.rim}" stop-opacity=".3"/><stop offset="1" stop-color="white"/></linearGradient>
    <radialGradient id="${id}-lens" cx=".5" cy=".4" r=".63">
    <stop offset=".55" stop-color="#FFF" stop-opacity="0"/><stop offset=".85" stop-color="${p.rim}" stop-opacity=".18"/><stop offset=".94" stop-color="white" stop-opacity=".31"/><stop offset="1" stop-color="white" stop-opacity=".67"/></radialGradient>
    <radialGradient id="${id}-pool" gradientUnits="userSpaceOnUse" cx="21" cy="18" r="57" data-rox-light="1">
      <stop stop-color="white" stop-opacity=".92"/><stop offset="1" stop-color="#FFF" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="${id}-shine" gradientUnits="userSpaceOnUse" x1="23" y1="4" x2="72" y2="83" data-rox-light=".74">
     <stop stop-color="white" stop-opacity="0"/><stop offset=".28" stop-color="white" stop-opacity="0"/><stop offset=".4" stop-color="white" stop-opacity=".42"/><stop offset=".415" stop-color="white" stop-opacity=".21"/><stop offset=".6" stop-color="#FFF" stop-opacity="0"/><stop offset=".9" stop-color="${p.specular}" stop-opacity=".22"/><stop offset="1" stop-color="#FFF" stop-opacity=".05"/>
    </linearGradient>`
    : '';
  const prism = material === 'prism';
  return `<defs>
  <linearGradient id="${id}-plate" x1="0" y1="0" x2="${prism ? '.5' : '0'}" y2="1">
   <stop stop-color="#FFF"/><stop offset=".45" stop-color="${p.sky}"/><stop offset=".89" stop-color="${prism ? '#CFD1FF' : '#D2E9FA'}"/><stop offset="1" stop-color="${p.base}"/>
  </linearGradient>
  <linearGradient id="${id}-metal" gradientUnits="userSpaceOnUse" x1="29" y1="16" x2="63" y2="85" ${glass ? 'data-rox-light=".30"' : ''}>
    <stop stop-color="${glass ? p.ink : '#425D76'}"/><stop offset=".21" stop-color="${glass ? p.specular : '#849EB3'}"/><stop offset=".32" stop-color="${glass ? p.ink : '#506C82'}"/><stop offset=".51" stop-color="${p.shade}"/><stop offset=".7" stop-color="${glass ? p.ink : '#6D889F'}"/><stop offset=".81" stop-color="${p.specular}"/><stop offset="1" stop-color="${glass ? p.ink : '#435E76'}"/>
  </linearGradient>${bevel}</defs>
  <rect ${rect} fill="${url('plate')}" fill-opacity="${p.opacity}" stroke="${p.rim}" stroke-opacity=".68" stroke-width="${glass ? 1.25 : 0.72}"/>
  ${
    glass
      ? `<rect ${rect} fill="${url('lens')}"/>
  <rect ${rect} fill="${url('pool')}"/>
  <rect x="1.25" y="1.25" width="97.5" height="97.5" rx="20.65" fill="none" stroke="${url('edge')}" stroke-width="1.8"/>
  <rect x="3.3" y="3.3" width="93.4" height="93.4" rx="18.7" fill="none" stroke="#fff" stroke-opacity=".64" stroke-width=".5"/>
  <path d="M7 20Q9 6 25 5H74Q87 5 91 14" fill="none" stroke="white" stroke-opacity=".69" stroke-width="1.2"/>
  <path d="M10 88Q14 96 28 96H73Q87 96 93 85" fill="none" stroke="white" stroke-opacity=".65" stroke-width=".86"/>
  <rect ${rect} fill="${url('shine')}"/>`
      : ''
  }`;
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
