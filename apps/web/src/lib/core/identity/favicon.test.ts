import { afterEach, expect, it, vi } from 'vitest';
import { attachFavicon } from './favicon';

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
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(
    ctx as unknown as CanvasRenderingContext2D
  );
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
