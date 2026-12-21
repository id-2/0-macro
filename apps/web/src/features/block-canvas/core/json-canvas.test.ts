import { describe, expect, it } from 'vitest';
import { isJsonCanvas } from './json-canvas';
import { loadCanvasFile } from './load-document';
import { plainRichText } from './text-codec';

const box = { x: 0, y: 0, width: 200, height: 80 };
const source = {
  nodes: [
    { id: 'g', type: 'group', label: 'Plan', ...box, width: 900 },
    { id: 'a', type: 'text', text: '# Hello', color: '4', ...box },
    { id: 'b', type: 'file', file: 'notes/World.md', ...box, x: 300 },
    { id: 'c', type: 'link', url: 'https://example.com', ...box, y: 400 },
  ],
  edges: [
    { id: 'e1', fromNode: 'a', toNode: 'b', label: 'then' },
    { id: 'e2', fromNode: 'a', fromSide: 'left', toNode: 'c', toEnd: 'none' },
    { id: 'e3', fromNode: 'a', toNode: 'missing' },
  ],
};

describe('JSON Canvas', () => {
  it('opens cards, groups and connections, and keeps the original file', () => {
    const result = loadCanvasFile(source, plainRichText);
    if (result.kind !== 'next') throw new Error(result.message);
    const { items } = result.file.document;

    expect(items.a).toMatchObject({
      type: 'rectangle',
      appearance: { stroke: '#22c55e' },
    });
    expect(JSON.stringify(items['b-text'])).toContain('notes/World.md');
    expect(JSON.stringify(items['c-text'])).toContain('https://example.com');
    expect(JSON.stringify(items['g-text'])).toContain('Plan');
    expect(JSON.stringify(items['e1-text'])).toContain('then');
    expect(items.e1).toMatchObject({
      type: 'connector',
      geometry: {
        start: { binding: { targetId: 'a', anchor: 'right' } },
        end: { binding: { targetId: 'b', anchor: 'left' } },
        startHead: 'none',
        endHead: 'arrow',
      },
    });
    expect(items.e2).toMatchObject({
      geometry: {
        start: { binding: { anchor: 'left' } },
        end: { binding: { anchor: 'top' } },
        endHead: 'none',
      },
    });
    expect(items.e3).toBeUndefined();
    expect(result.file.legacy?.source).toEqual(source);
  });

  it('ignores a color that is not one', () => {
    const nodes = [{ id: 'g', type: 'group', color: 'constructor', ...box }];
    expect(loadCanvasFile({ nodes }, plainRichText)).toMatchObject({
      kind: 'next',
      file: {
        document: { items: { g: { appearance: { stroke: '#9ca3af' } } } },
      },
    });
  });

  it('leaves our own canvases alone', () => {
    const own = {
      nodes: [
        { id: 'a', type: 'text', text: 'hi', ...box },
        { id: 'b', type: 'file', file: '0198c2ee-0000-7000-8000-000000000000' },
      ],
      edges: [{ id: 'e', from: { type: 'free', x: 0, y: 0 } }],
    };
    expect(isJsonCanvas(own)).toBe(false);
    const link = { id: 'l', type: 'link', url: 'https://example.com', ...box };
    const shape = { id: 's', type: 'shape', ...box };
    expect(isJsonCanvas({ nodes: [link] })).toBe(true);
    expect(isJsonCanvas({ nodes: [link, shape] })).toBe(false);
    expect(isJsonCanvas({ nodes: [{ ...link, sortOrder: 0 }] })).toBe(false);
    expect(isJsonCanvas({ ...source, version: 1 })).toBe(false);
    expect(isJsonCanvas({})).toBe(false);
    expect(isJsonCanvas(null)).toBe(false);
  });
});
