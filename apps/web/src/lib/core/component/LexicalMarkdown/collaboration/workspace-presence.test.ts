import type { PeerActivity } from '@rox-one/collaboration/collab/awareness';
import { createEditor } from 'lexical';
import { createRoot } from 'solid-js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  publishDocumentActivity,
  setDocumentCommenting,
} from './workspace-presence';

describe('publishDocumentActivity', () => {
  let dispose: (() => void) | undefined;
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    dispose?.();
    dispose = undefined;
    vi.useRealTimers();
  });

  function track() {
    const editor = createEditor({});
    const published: PeerActivity[] = [];
    const activity = createRoot((done) => {
      dispose = done;
      return publishDocumentActivity(editor, (next) => published.push(next));
    });
    return { editor, published, activity };
  }

  it('reads by default, edits for a while after an edit, then reads again', () => {
    const { published, activity } = track();
    expect(published.at(-1)).toBe('reading');

    activity.edited();
    expect(published.at(-1)).toBe('editing');

    vi.advanceTimersByTime(4_000);
    activity.edited();
    vi.advanceTimersByTime(4_000);
    expect(published.at(-1)).toBe('editing');

    vi.advanceTimersByTime(1_000);
    expect(published.at(-1)).toBe('reading');
  });

  it('comments while a comment is open, unless it is editing', () => {
    const { editor, published, activity } = track();
    setDocumentCommenting(editor, true);
    expect(published.at(-1)).toBe('commenting');

    activity.edited();
    expect(published.at(-1)).toBe('editing');
    vi.advanceTimersByTime(5_000);
    expect(published.at(-1)).toBe('commenting');

    setDocumentCommenting(editor, false);
    expect(published.at(-1)).toBe('reading');
  });

  it('keeps republishing an idle reader until disposed', () => {
    const { published } = track();
    const before = published.length;
    vi.advanceTimersByTime(6_000);
    expect(published.slice(before)).toEqual(['reading', 'reading', 'reading']);

    dispose?.();
    dispose = undefined;
    vi.advanceTimersByTime(6_000);
    expect(published).toHaveLength(before + 3);
  });
});
