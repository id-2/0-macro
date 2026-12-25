import { describe, expect, it } from 'vitest';
import {
  connectShapes,
  createAgentCanvasBridge,
  createInMemoryCanvasAdapter,
  escapeSvgText,
  exportSvg,
  readScene,
  sanitizeSvgColor,
  upsertShapes,
} from './agent-canvas-bridge';

describe('agent-canvas-bridge', () => {
  it('reads defensive snapshots so callers cannot mutate adapter state', () => {
    const adapter = createInMemoryCanvasAdapter({
      shapes: [
        {
          id: 'box-1',
          kind: 'rectangle',
          x: 10,
          y: 20,
          width: 120,
          height: 80,
          label: 'Start',
          metadata: { role: 'entry' },
        },
      ],
    });
    const snapshot = readScene(adapter);
    (snapshot.shapes[0] as { label?: string }).label = 'Mutated';
    expect(readScene(adapter).shapes[0]?.label).toBe('Start');
  });

  it('upserts shapes atomically, tracking created vs updated ids', () => {
    const adapter = createInMemoryCanvasAdapter();
    const first = upsertShapes(adapter, [
      {
        id: 'a',
        kind: 'rectangle',
        x: 0,
        y: 0,
        width: 100,
        height: 60,
        label: 'A',
      },
      {
        id: 'b',
        kind: 'ellipse',
        x: 160,
        y: 0,
        width: 100,
        height: 60,
        label: 'B',
      },
    ]);
    expect(first.created).toEqual(['a', 'b']);
    expect(first.updated).toEqual([]);

    const second = upsertShapes(adapter, [
      {
        id: 'a',
        kind: 'diamond',
        x: 20,
        y: 10,
        width: 110,
        height: 70,
        label: 'A2',
      },
      {
        id: 'c',
        kind: 'sticky',
        x: 320,
        y: 20,
        width: 120,
        height: 90,
        label: 'Note',
      },
    ]);
    expect(second.created).toEqual(['c']);
    expect(second.updated).toEqual(['a']);
    expect(second.scene.shapes.map((shape) => shape.id)).toEqual([
      'a',
      'b',
      'c',
    ]);
    expect(second.scene.shapes[0]?.kind).toBe('diamond');
    expect(second.scene.shapes[0]?.label).toBe('A2');

    expect(() =>
      upsertShapes(adapter, [
        {
          id: 'valid',
          kind: 'rectangle',
          x: 0,
          y: 0,
          width: 40,
          height: 40,
        },
        {
          id: 'bad',
          kind: 'rectangle',
          x: 0,
          y: 0,
          width: 0,
          height: 40,
        },
      ])
    ).toThrow(/Invalid dimensions/);
    expect(readScene(adapter).shapes.map((shape) => shape.id)).toEqual([
      'a',
      'b',
      'c',
    ]);
  });

  it('connects existing shapes and rejects missing endpoints atomically', () => {
    const adapter = createInMemoryCanvasAdapter({
      shapes: [
        { id: 's1', kind: 'rectangle', x: 0, y: 0, width: 100, height: 60 },
        { id: 's2', kind: 'rectangle', x: 200, y: 0, width: 100, height: 60 },
      ],
    });
    const connected = connectShapes(adapter, [
      {
        id: 'e1',
        fromId: 's1',
        toId: 's2',
        fromAnchor: 'right',
        toAnchor: 'left',
        label: 'calls',
      },
    ]);
    expect(connected.created).toEqual(['e1']);
    expect(connected.updated).toEqual([]);

    const updated = connectShapes(adapter, [
      {
        id: 'e1',
        fromId: 's1',
        toId: 's2',
        label: 'depends on',
      },
    ]);
    expect(updated.updated).toEqual(['e1']);
    expect(updated.scene.connectors[0]?.label).toBe('depends on');

    expect(() =>
      connectShapes(adapter, [{ id: 'e2', fromId: 's1', toId: 'missing' }])
    ).toThrow(/missing target shape "missing"/);
    expect(readScene(adapter).connectors).toHaveLength(1);
  });

  it('escapes SVG text, ids, and titles and sanitizes unsafe color values', () => {
    expect(escapeSvgText('<script>"x" & \'y\'\u0000</script>')).toBe(
      '&lt;script&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/script&gt;'
    );
    expect(sanitizeSvgColor('url(javascript:alert(1))', '#ffffff')).toBe(
      '#ffffff'
    );
    expect(sanitizeSvgColor('var(--color-accent)', '#ffffff')).toBe(
      'var(--color-accent)'
    );
    expect(sanitizeSvgColor('#1a2b3c', '#ffffff')).toBe('#1a2b3c');

    const bridge = createAgentCanvasBridge(createInMemoryCanvasAdapter());
    bridge.upsertShapes([
      {
        id: 'node-"1"<>',
        kind: 'rectangle',
        x: 10,
        y: 10,
        width: 100,
        height: 50,
        label: '<img src=x onerror="alert(1)"> & notes',
        fill: 'red" onclick="alert(1)',
        stroke: 'var(--color-edge)',
      },
      {
        id: 'node-2',
        kind: 'text',
        x: 140,
        y: 20,
        width: 80,
        height: 30,
        label: 'Safe label',
      },
    ]);
    bridge.connectShapes([
      {
        id: 'edge-"1"',
        fromId: 'node-"1"<>',
        toId: 'node-2',
        label: '<a & b>',
      },
    ]);

    const svg = bridge.exportSvg({
      title: 'Diagram <1> & "2"',
      background: 'url(evil)',
    });
    expect(svg).toContain(
      '<title>Diagram &lt;1&gt; &amp; &quot;2&quot;</title>'
    );
    expect(svg).toContain('data-shape-id="node-&quot;1&quot;&lt;&gt;"');
    expect(svg).toContain(
      '&lt;img src=x onerror=&quot;alert(1)&quot;&gt; &amp; notes'
    );
    expect(svg).toContain('&lt;a &amp; b&gt;');
    expect(svg).toContain('stroke="var(--color-edge)"');
    expect(svg).not.toContain('<img');
    expect(svg).not.toContain('onclick=');
    expect(svg).not.toContain('url(evil)');
  });

  it('exports a valid empty SVG canvas when no shapes exist', () => {
    const adapter = createInMemoryCanvasAdapter();
    const svg = exportSvg(adapter);
    expect(svg).toContain('viewBox="0 0 320 180"');
    expect(svg).toContain('<svg xmlns="http://www.w3.org/2000/svg"');
  });
});
