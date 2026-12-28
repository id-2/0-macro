import { screenToWorld, worldToScreen } from '@rox-one/graphics';
import { describe, expect, it } from 'vitest';
import {
  connectOrder,
  fitCards,
  HEIGHT,
  resolveLayout,
  reveal,
  sameLayout,
  stepOrder,
  WIDTH,
} from './flow-board';

describe('routine order', () => {
  it('resplices every directed pair into exactly one chain, independent of drag direction', () => {
    const ids = ['a', 'b', 'c', 'd'];
    for (const source of ids)
      for (const target of ids) {
        if (source === target) continue;
        const from = { id: source, side: 'output' as const };
        const to = { id: target, side: 'input' as const };
        const reordered = connectOrder(ids, from, to) ?? [];
        expect(connectOrder(ids, to, from)).toEqual(reordered);
        expect(reordered[reordered.indexOf(source) + 1]).toBe(target);
        expect(reordered.filter((id) => id !== target)).toEqual(
          ids.filter((id) => id !== target)
        );
        expect(reordered).toHaveLength(ids.length);
      }
    expect(ids).toEqual(['a', 'b', 'c', 'd']);
  });
  it('rejects self links, stale targets and ambiguous nodes', () => {
    const from = { id: 'one', side: 'output' as const };
    const to = { id: 'two', side: 'input' as const };
    expect(
      connectOrder(['one', 'two'], from, { ...from, side: 'input' })
    ).toBeUndefined();
    expect(connectOrder(['one'], from, to)).toBeUndefined();
    expect(
      connectOrder(['one', 'two'], from, { ...to, side: 'output' })
    ).toBeUndefined();
    expect(connectOrder(['one', 'two', 'one'], from, to)).toBeUndefined();
  });
  it('can place the selected step first with a keyboard command', () => {
    expect(stepOrder(['a', 'b', 'c'], 'b', -1)).toEqual(['b', 'a', 'c']);
    expect(stepOrder(['a', 'b'], 'a', -1)).toBeUndefined();
    expect(stepOrder(['a', 'b'], 'b', 1)).toBeUndefined();
  });
});

describe('layout is not a program', () => {
  it('preserves manual positions on reorder, filling only missing positions', () => {
    const saved = { x: { x: 0, y: 0 }, y: { x: 296, y: 0 } };
    const ordered = resolveLayout(['y', 'new', 'x'], saved, false);
    expect(ordered.get('x')).toEqual(saved.x);
    expect(ordered.get('y')).toEqual(saved.y);
    expect(ordered.get('new')?.x).toBeGreaterThan(296 + WIDTH);
    expect(sameLayout(saved, Object.fromEntries(ordered))).toBe(false);
    expect(sameLayout(saved, { y: saved.y, x: saved.x })).toBe(true);
  });
  it('fits 40 nodes and reveals a readable focused card on a phone', () => {
    const ids = Array.from({ length: 40 }, (_, i) => String(i));
    const size = { width: 320, height: 360 };
    const layout = resolveLayout(ids, {}, true);
    const end = layout.get('39');
    if (!end) throw Error('missing node');
    const camera = fitCards(layout, size);
    expect(worldToScreen(camera, { ...end, y: end.y + HEIGHT }).y).toBeLessThan(
      size.height
    );
    const close = reveal(camera, end, size);
    expect(close.scale).toBeGreaterThanOrEqual(0.75);
    const p = worldToScreen(close, end);
    expect(p.x).toBeGreaterThan(0);
    expect(p.y).toBeGreaterThan(0);
    expect(screenToWorld(close, p).y).toBeCloseTo(end.y);
  });
});
