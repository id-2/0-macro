import { EphemeralStore, type Value } from 'loro-crdt';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  aiLabel,
  DEFAULT_EDITOR_NAME,
  realAwarenessSource,
  resolveTextOwner,
} from './awareness-source';
import { PeerPool } from './peer-pool';

describe('aiLabel', () => {
  it('suffixes the editor name so the web client pins its cursor tag', () => {
    expect(aiLabel('Macro')).toBe('Macro (AI)');
    expect(aiLabel('  Grunk  ')).toBe('Grunk (AI)');
  });

  it('does not double the suffix', () => {
    expect(aiLabel('Wolf (AI)')).toBe('Wolf (AI)');
  });

  it('cuts an overlong name instead of rejecting it', () => {
    const label = aiLabel('x'.repeat(200));
    expect(label).toBe(`${'x'.repeat(64)} (AI)`);
  });

  it('labels an edit that names no editor as Macro', () => {
    expect(aiLabel(DEFAULT_EDITOR_NAME)).toBe('Macro (AI)');
  });
});

// Duck-typed fake loro containers (kind/get), matching what resolveTextOwner reads.
function textC() {
  return {
    kind: () => 'Text',
    length: 10,
    getCursor: (offset: number) => ({
      encode: () => new Uint8Array([offset]),
    }),
  };
}
function mapC(id: string, fields: { text?: unknown; children?: unknown[] }) {
  return {
    kind: () => 'Map',
    get: (k: string) => {
      if (k === '$') return { getShallowValue: () => ({ id }) };
      if (k === 'text') return fields.text;
      if (k === 'children')
        return fields.children ? { toArray: () => fields.children } : undefined;
      return undefined;
    },
  };
}
function fakeLoro(containers: Record<string, unknown>) {
  const mirror = { getContainerIds: () => Object.keys(containers) } as any;
  const doc = { getContainerById: (cid: string) => containers[cid] } as any;
  return { mirror, doc };
}

describe('resolveTextOwner (cursor-walk fix)', () => {
  it('a text-node container resolves to itself', () => {
    const t = textC();
    const { mirror, doc } = fakeLoro({ c1: mapC('t1', { text: t }) });
    expect(resolveTextOwner(mirror, doc, 't1')).toEqual({
      text: t,
      nodeId: 't1',
    });
  });

  it('a block whose text lives in a child resolves to the CHILD text-node id', () => {
    const childText = textC();
    const block = mapC('b1', { children: [mapC('t2', { text: childText })] });
    const { mirror, doc } = fakeLoro({ c1: block });
    // block id in, but the owner is the child text node (so the caret can walk)
    expect(resolveTextOwner(mirror, doc, 'b1')).toEqual({
      text: childText,
      nodeId: 't2',
    });
  });

  it('finds text nested deeper than direct children (DFS): list item → paragraph → text', () => {
    const deepText = textC();
    const item = mapC('li1', {
      children: [mapC('p1', { children: [mapC('t9', { text: deepText })] })],
    });
    const { mirror, doc } = fakeLoro({ c1: item });
    expect(resolveTextOwner(mirror, doc, 'li1')).toEqual({
      text: deepText,
      nodeId: 't9',
    });
  });

  it('returns null for an unknown id or a block with no text anywhere', () => {
    const { mirror, doc } = fakeLoro({
      c1: mapC('b1', { children: [mapC('img', {})] }),
    });
    expect(resolveTextOwner(mirror, doc, 'missing')).toBeNull();
    expect(resolveTextOwner(mirror, doc, 'b1')).toBeNull();
  });
});

describe('realAwarenessSource (no live mirror)', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  type Seen = {
    user: { userId: string };
    selection: Value;
    activity: string;
  };
  /** What a reader's client decodes from the latest broadcast. */
  function readerSees(sent: Uint8Array[]) {
    const reader = new EphemeralStore<Record<string, Seen>>(30_000);
    reader.apply(sent.at(-1)!);
    return Object.values(reader.getAllStates()).map((state) => ({
      user: state?.user.userId,
      caret: state?.selection != null,
      activity: state?.activity,
    }));
  }

  function writer(name = 'Sam (AI)') {
    const sent: Uint8Array[] = [];
    const { mirror, doc } = fakeLoro({ c1: mapC('t1', { text: textC() }) });
    const src = realAwarenessSource({
      mirror,
      doc,
      send: (bytes) => sent.push(bytes),
      name,
      color: 'red',
    });
    return { sent, src };
  }

  it('lists the writer as thinking from the moment it is borrowed', () => {
    const { sent } = writer();
    expect(readerSees(sent)).toEqual([
      { user: 'Sam (AI)', caret: false, activity: 'thinking' },
    ]);
  });

  it('broadcasts the borrowed peer name as the cursor user readers see', async () => {
    const sent: Uint8Array[] = [];
    const { mirror, doc } = fakeLoro({ c1: mapC('t1', { text: textC() }) });
    const pool = PeerPool.forEditor('Macro');
    const [a, b] = await Promise.all([pool.borrow(), pool.borrow()]);
    for (const peer of [a, b]) {
      realAwarenessSource({
        mirror,
        doc,
        send: (bytes) => sent.push(bytes),
        name: peer.name,
        color: peer.color,
      }).apply({ type: 'cursor', node: 't1', at: 3 });
    }

    // Decode what a reader's client would: two cursors, both labelled Macro.
    const reader = new EphemeralStore<Record<string, Seen>>(30_000);
    for (const bytes of sent) reader.apply(bytes);
    const users = Object.values(reader.getAllStates()).map(
      (state) => state?.user.userId
    );
    expect(users).toEqual(['Macro (AI)', 'Macro (AI)']);
  });

  it('reports editing while steps arrive and thinking while the writer waits', () => {
    const { sent, src } = writer();

    src.apply({ type: 'cursor', node: 't1', at: 1 });
    expect(readerSees(sent)).toEqual([
      { user: 'Sam (AI)', caret: true, activity: 'editing' },
    ]);

    vi.advanceTimersByTime(1_000);
    src.apply({ type: 'cursor', node: 't1', at: 2 });
    vi.advanceTimersByTime(1_000);
    expect(readerSees(sent)[0].activity).toBe('editing');

    vi.advanceTimersByTime(2_000);
    expect(readerSees(sent)).toEqual([
      { user: 'Sam (AI)', caret: true, activity: 'thinking' },
    ]);

    src.apply({ type: 'highlight', node: 't1', span: { start: 0, end: 4 } });
    expect(readerSees(sent)[0].activity).toBe('editing');
  });

  it('keeps live awareness alive until clear removes it', () => {
    const { sent, src } = writer();
    src.apply({ type: 'cursor', node: 't1', at: 3 });
    const before = sent.length;

    vi.advanceTimersByTime(2_000);
    expect(sent).toHaveLength(before + 1);

    src.clear();
    vi.advanceTimersByTime(2_000);
    expect(readerSees(sent)).toEqual([]);

    const after = sent.length;
    vi.advanceTimersByTime(4_000);
    expect(sent).toHaveLength(after);
  });

  it('drops the caret but keeps the writer listed when its target no longer resolves', () => {
    const { sent, src } = writer();
    src.apply({ type: 'cursor', node: 't1', at: 3 });
    src.apply({ type: 'cursor', node: 'missing', at: 0 });
    expect(readerSees(sent)).toEqual([
      { user: 'Sam (AI)', caret: false, activity: 'editing' },
    ]);
  });
});
