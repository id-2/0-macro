import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { attachFavicon } from './favicon';
import { isMaterial, lightPosition, materials } from './finish';
import {
  durationOf,
  flowFrame,
  glyphs,
  presets,
  readFlow,
  transitionFrame,
} from './flow';
import { contour, effectCount, glyph } from './geometry';
import { frame, initial, sections, signatureMs, still } from './motion';
import { animateMark } from './player';
import { productSvg, products } from './products';

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('keeps the unread marker on a PNG-only tab without reviving a cleared badge', () => {
  vi.stubGlobal('Path2D', undefined);
  const base = 'https://example.org/rox.png';
  const link = document.createElement('link');
  link.href = base;
  link.type = 'image/png';
  let image!: StaticImage;
  class StaticImage {
    onload: (() => void) | null = null;
    constructor() {
      image = this;
    }
  }
  vi.stubGlobal('Image', StaticImage);
  const drawImage = vi.fn();
  const ctx = {
    canvas: { toDataURL: () => 'data:image/png;base64,AAAA' },
    drawImage,
    beginPath: vi.fn(),
    clearRect: vi.fn(),
    arc: vi.fn(),
    fill: vi.fn(),
    stroke: vi.fn(),
  };
  const canvas = document.createElement('canvas');
  Object.assign(canvas, { getContext: () => ctx });
  vi.spyOn(document, 'createElement').mockReturnValueOnce(canvas);
  const tab = attachFavicon(link);
  expect(tab).toBeDefined();
  tab?.setBadge('#00ff00');
  tab?.setBadge(undefined);
  image.onload?.();
  expect(drawImage).not.toHaveBeenCalled();
  expect(link.href).toBe(base);
  tab?.setBadge('#00ff00');
  expect(link.href).toBe('data:image/png;base64,AAAA');
  tab?.setState('download');
  expect(drawImage).toHaveBeenCalledOnce();
  tab?.dispose();
  expect(image.onload).toBeNull();
  expect(link.href).toBe(base);
});

describe('shared mark clock', () => {
  const pending = new Map<number, FrameRequestCallback>();
  const motion = Object.assign(new EventTarget(), { matches: false });
  const stop: Array<() => void> = [];
  let hidden = false;

  beforeEach(() => {
    vi.useFakeTimers();
    hidden = motion.matches = false;
    vi.spyOn(document, 'hidden', 'get').mockImplementation(() => hidden);
    vi.stubGlobal('matchMedia', () => motion);
    vi.stubGlobal('IntersectionObserver', undefined);
    let id = 0;
    vi.stubGlobal('requestAnimationFrame', (draw: FrameRequestCallback) => {
      pending.set(++id, draw);
      return id;
    });
    vi.stubGlobal('cancelAnimationFrame', (key: number) => pending.delete(key));
  });

  afterEach(() => {
    for (const dispose of stop.splice(0)) dispose();
    pending.clear();
    vi.useRealTimers();
  });

  function play(state: 'idle' | 'intro' | 'download' | 'loading') {
    const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    const dispose = animateMark(path, state);
    if (dispose) stop.push(dispose);
    return path;
  }

  function paint(now: number) {
    const callbacks = [...pending.values()];
    pending.clear();
    for (const callback of callbacks) callback(now);
  }

  it.each([60, 120])('keeps simultaneous transfers in phase at %i Hz', (hz) => {
    const a = play('download');
    const b = play('download');
    let changes = 0;
    for (let n = 1; n <= hz; n++) {
      const before = a.getAttribute('d');
      paint((1000 * n) / hz);
      if (a.getAttribute('d') !== before) changes++;
      expect(a.getAttribute('d')).toBe(b.getAttribute('d'));
      expect(pending.size).toBe(1);
    }
    expect(changes).toBeGreaterThanOrEqual(58);
    expect(changes).toBeLessThanOrEqual(60);
  });

  it('sleeps on holds, wakes for a new transfer and stops when hidden or unmounted', () => {
    play('loading');
    paint(0);
    expect(pending.size).toBe(0);
    expect(vi.getTimerCount()).toBe(1);
    play('download');
    expect(pending.size).toBe(1);
    expect(vi.getTimerCount()).toBe(0);
    hidden = true;
    document.dispatchEvent(new Event('visibilitychange'));
    expect(pending.size).toBe(0);
    hidden = false;
    document.dispatchEvent(new Event('visibilitychange'));
    expect(pending.size).toBe(1);
    for (const dispose of stop.splice(0)) dispose();
    document.dispatchEvent(new Event('visibilitychange'));
    expect(pending.size).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('keeps the login and idle marks together through the second loop', () => {
    const mark = play('intro');
    const small = play('idle');
    for (const t of [0, 930, 1500, 2700, 3600, 4530, 5100, 6300, 7200]) {
      vi.advanceTimersByTime(t - performance.now());
      paint(t);
      expect(mark.getAttribute('d')).toBe(frame('idle', t));
      expect(small.getAttribute('d')).toBe(mark.getAttribute('d'));
    }
    expect(frame('idle', signatureMs + 1500)).toBe(contour('o', 'o', 0, 1));
    expect(frame('intro', signatureMs + 2700)).toBe(contour('x', 'x', 0, 1));
    expect(frame('idle', signatureMs)).toBe(initial);
    motion.matches = true;
    motion.dispatchEvent(new Event('change'));
    expect(mark.getAttribute('d')).toBe(initial);
    const mounted = play('intro');
    expect(pending.size).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
    motion.matches = false;
    motion.dispatchEvent(new Event('change'));
    expect(pending.size).toBe(1);
    paint(8100);
    expect(mounted.getAttribute('d')).toBe(mark.getAttribute('d'));
    expect(mark.getAttribute('d')).not.toBe(initial);
  });

  it('distinguishes a failed transfer from the X in the intro and preserves the unread dot', () => {
    class Path {
      constructor(readonly d: string) {}
    }
    vi.stubGlobal('Path2D', Path);
    const link = document.createElement('link');
    const canvas = document.createElement('canvas');
    let shape = '';
    let overlay = '';
    let ink = '';
    let fill = '';
    const ctx = {
      canvas,
      strokeStyle: '',
      fillStyle: '',
      setTransform() {},
      beginPath() {},
      roundRect() {},
      arc() {},
      clearRect() {
        shape = overlay = ink = fill = '';
      },
      stroke(path?: Path) {
        if (!path) return;
        if (shape) {
          overlay = path.d;
          return;
        }
        shape = path.d;
        ink = this.strokeStyle;
      },
      fill() {
        fill = this.fillStyle;
      },
    };
    Object.assign(canvas, {
      getContext: () => ctx,
      toDataURL: () => 'data:image/png;base64,AAAA',
    });
    vi.spyOn(document, 'createElement').mockReturnValueOnce(canvas);
    const tab = attachFavicon(link);
    if (!tab) throw new Error('Missing favicon controller');
    stop.push(tab.dispose);
    tab.setBadge('#abcdef');
    vi.advanceTimersByTime(2700);
    const letter = shape;
    expect(ink).toBe('#4F91BC');
    expect(letter).not.toBe(initial);
    tab.setMaterial('prism');
    expect(shape).toBe(letter);
    expect(ink).toBe('#434D92');
    expect(fill).toBe('#abcdef');
    motion.matches = true;
    motion.dispatchEvent(new Event('change'));
    expect(shape).toBe(initial);
    expect(vi.getTimerCount()).toBe(0);
    motion.matches = false;
    motion.dispatchEvent(new Event('change'));
    expect(shape).toBe(letter);
    expect(vi.getTimerCount()).toBe(1);
    tab.setState('error');
    expect(shape).toBe(letter);
    expect(overlay).toBe(still('error'));
    expect(ink).toBe('#A33957');
    expect(fill).toBe('#abcdef');
    tab.setState('idle');
    hidden = true;
    document.dispatchEvent(new Event('visibilitychange'));
    vi.advanceTimersByTime(2400);
    expect(shape).toBe(contour('o', 'o', 0, 1));
    expect(overlay).toBe('');
    expect(fill).toBe('#abcdef');
    tab.dispose();
    expect(vi.getTimerCount()).toBe(0);
  });
});

it('exports a static fallback and a finite contour for every section', () => {
  expect(new Set(products)).toEqual(new Set(Object.keys(sections)));
  for (const material of materials) {
    const vectors = new Set<string>();
    for (const product of products) {
      const svg = productSvg(material, product, true);
      expect(svg).not.toMatch(/NaN|Infinity|undefined|<script/);
      expect(svg).toContain('prefers-reduced-motion');
      expect(svg).toContain('<animate');
      const still = productSvg(material, product);
      expect(still).not.toContain('<animate');
      vectors.add(still);
    }
    expect(vectors.size).toBe(products.length);
  }
});
it('limits the reflection to the lens and treats unsupported material names as unknown', () => {
  expect(lightPosition(-8, 6)).toEqual(lightPosition(-1, 1));
  expect(lightPosition(NaN, Infinity)).toEqual(lightPosition(0, 0));
  expect(isMaterial('toString')).toBe(false);
  expect(isMaterial('prism')).toBe(true);
});

it('keeps only bounded motion instructions and loops at the exact seam', () => {
  const step = { symbol: 2, fx: 20, hold: 0.68, move: 1.12, svg: 'ignore me' };
  const value = {
    format: 'rox-one',
    version: 4,
    material: 'prism',
    reflections: false,
    steps: [step, { ...step, symbol: 8, fx: 21 }],
  };
  const flow = readFlow(JSON.stringify(value));
  if (!flow) throw Error('missing flow');
  expect(flow.reflections).toBe(false);
  const old = JSON.stringify({ ...value, material: 'titanium' });
  expect(readFlow(old)?.material).toBe('clear');
  expect(flow.steps[0]).not.toHaveProperty('svg');
  expect(flowFrame(flow.steps, 0).path).toBe(initial);
  expect(flowFrame(flow.steps, 1100).path).not.toBe(initial);
  expect(flowFrame(flow.steps, durationOf(flow.steps)).path).toBe(initial);
  for (const steps of [
    [],
    Array(41).fill(step),
    [{ ...step, symbol: glyphs.length }],
    [{ ...step, fx: effectCount }],
    [{ ...step, move: 0 }],
    [{ ...step, hold: '2' }],
  ]) {
    expect(readFlow(JSON.stringify({ ...value, steps }))).toBeUndefined();
  }
});

it('holds a readable compass pose at each turn and closes the loading loop', () => {
  expect(materials).toEqual(['clear', 'frost', 'prism']);
  const track = presets.Play;
  const poses = track.map((step) => glyphs[step.symbol]);
  expect(poses).toEqual([
    'r',
    'o',
    'squircle',
    'square',
    'x',
    'arrow',
    'up',
    'right',
    'play',
    'triangle',
  ]);
  let ms = 0;
  for (const step of track) {
    const pose = glyphs[step.symbol];
    const path = contour(pose, pose, 0, 1);
    expect(frame('loading', ms + step.hold * 500)).toBe(path);
    ms += (step.hold + step.move) * 1000;
  }
  expect(frame('loading', ms)).toBe(initial);
  expect(durationOf(presets.Sprint)).toBeLessThan(durationOf(track));
});

it('keeps the legacy indices and imports every new preset without a broken seam', () => {
  expect(glyph.arrow).toBe(7);
  expect(glyph.o).toBe(8);
  const distinct = new Set(glyphs.map((g) => contour(g, g, 0, 1)));
  expect(distinct.size).toBe(glyphs.length);
  for (const steps of Object.values(presets)) {
    const flow = readFlow(
      JSON.stringify({ format: 'rox-one', version: 4, steps })
    );
    expect(flow?.steps).toEqual(steps);
    expect(flowFrame(steps, durationOf(steps))).toEqual(flowFrame(steps, 0));
  }
  for (const a of glyphs) {
    for (const b of glyphs) {
      for (let effect = 57; effect <= effectCount; effect++) {
        const path = contour(a, b, 0.5, effect);
        if (/NaN|Infinity|undefined/.test(path))
          throw Error(`${a}/${b}/${effect}`);
      }
    }
  }
});

it('exports explicit hold coordinates and a reduced-motion fallback for the main mark', () => {
  for (const steps of Object.values(presets)) {
    const svg = productSvg('clear', undefined, true, steps);
    expect(svg).toContain('prefers-reduced-motion');
    expect(svg).toContain(`dur="${durationOf(steps)}ms"`);
    const times = svg
      .match(/keyTimes="([^"]+)"/)?.[1]
      .split(';')
      .map(Number);
    expect(times?.[0]).toBe(0);
    expect(times?.at(-1)).toBe(1);
    expect(times?.every((time, i) => !i || time > times[i - 1])).toBe(true);
    expect(svg.match(/values="([^"]+)"/)?.[1].split(';')).toHaveLength(
      times?.length ?? 0
    );
  }
});

it('turns through a horizontal pose instead of flattening two opposing arrows', () => {
  const left = contour('left', 'left', 0, 1);
  for (const effect of [1, 18, 19, 24, 25]) {
    expect(contour('up', 'down', 0.5, effect)).toBe(left);
  }
});

it('scrubs the last transition into the first pose without including its hold', () => {
  const steps = [
    { symbol: glyph.play, fx: 60, hold: 2, move: 0.5 },
    { symbol: glyph.right, fx: 64, hold: 1, move: 0.25 },
  ];
  expect(transitionFrame(steps, 1, 0.5)).toBe(flowFrame(steps, 3625).path);
  expect(transitionFrame(steps, 1, 1)).toBe(flowFrame(steps, 0).path);
  const one = steps.slice(1);
  expect(transitionFrame(one, 0, 0.5)).toBe(flowFrame(one, 1125).path);
  expect(transitionFrame(one, 0, 1)).toBe(transitionFrame(one, 0, 0));
});
