import { t } from '@app/lib/i18n';
import { render } from 'solid-js/web';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { BlockCalendar, BlockKanban, BlockMindMap } from './BlockLayouts';
import type { BlockViewRow } from './block-views';

function row(key: string, fields: Record<string, string>): BlockViewRow {
  return {
    key,
    id: key,
    depth: 0,
    text: `Block ${key}`,
    heading: false,
    hasChildren: false,
    tags: [],
    fields,
    fieldTypes: {},
  };
}

function drag(card: Element, target: Element) {
  card.dispatchEvent(new Event('dragstart', { bubbles: true }));
  const over = new Event('dragover', { bubbles: true, cancelable: true });
  target.dispatchEvent(over);
  target.dispatchEvent(new Event('drop', { bubbles: true, cancelable: true }));
  return over.defaultPrevented;
}

describe('layouts that move blocks', () => {
  let dispose: (() => void) | undefined;
  beforeEach(() => {
    vi.stubGlobal(
      'ResizeObserver',
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      }
    );
  });
  afterEach(() => {
    dispose?.();
    document.body.innerHTML = '';
    vi.unstubAllGlobals();
  });

  it('sets the column property when a card is dropped on another column', () => {
    const open = row('a', { Status: 'Open' });
    const done = row('b', { Status: 'Done' });
    const onField = vi.fn();
    dispose = render(
      () => (
        <BlockKanban
          group="field:Status"
          groups={
            new Map([
              ['Open', [open]],
              ['Done', [done]],
            ])
          }
          onOpen={() => {}}
          onField={onField}
        />
      ),
      document.body
    );
    const column = document.querySelector('section[aria-label="Done"]');
    const card = document
      .querySelector('section[aria-label="Open"]')
      ?.querySelector('[draggable="true"]');
    expect(column && card).toBeTruthy();
    if (!column || !card) return;
    expect(drag(card, column)).toBe(true);
    expect(onField).toHaveBeenCalledWith(open, 'Status', 'Done');
    // Every card has a status, yet a column clears it.
    expect(
      document.querySelector(
        `section[aria-label="${t('markdownEditor.viewNoValue')}"]`
      )
    ).not.toBeNull();
  });

  it('does not offer to move cards grouped by tag or read from other documents', () => {
    const local = row('a', { Status: 'Open' });
    const remote = {
      ...row('b', { Status: 'Open' }),
      source: { documentId: 'd', documentName: 'Other' },
    };
    dispose = render(
      () => (
        <>
          <BlockKanban
            group="tag"
            groups={new Map([['', [local]]])}
            onOpen={() => {}}
            onField={() => {}}
          />
          <BlockKanban
            group="field:Status"
            groups={new Map([['Open', [remote]]])}
            onOpen={() => {}}
            onField={() => {}}
          />
        </>
      ),
      document.body
    );
    expect(document.querySelector('[draggable="true"]')).toBeNull();
  });

  it('moves a block to the day it is dropped on', () => {
    const now = new Date();
    const first = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-01`;
    const second = `${first.slice(0, 8)}02`;
    const block = {
      ...row('a', { Due: first }),
      fieldTypes: { Due: 'date' as const },
    };
    const onField = vi.fn();
    dispose = render(
      () => (
        <BlockCalendar
          rows={[block]}
          field="Due"
          onOpen={() => {}}
          onField={onField}
        />
      ),
      document.body
    );
    const days = document.querySelectorAll('section');
    const card = document.querySelector('[draggable="true"]');
    const from = card?.closest('section');
    const index = from ? [...days].indexOf(from) : -1;
    expect(index).toBeGreaterThanOrEqual(0);
    if (!card) return;
    drag(card, days[index + 1]);
    expect(onField).toHaveBeenCalledWith(block, 'Due', second);
  });

  it('opens up a calendar day that has more blocks than it shows', () => {
    const now = new Date();
    const due = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-10`;
    const rows = Array.from({ length: 8 }, (_, i) => ({
      ...row(`k${i}`, { Due: due }),
      fieldTypes: { Due: 'date' as const },
    }));
    dispose = render(
      () => <BlockCalendar rows={rows} field="Due" onOpen={() => {}} />,
      document.body
    );
    const shown = () =>
      document.querySelectorAll('section [aria-label^="Block k"]').length;
    expect(shown()).toBe(5);
    const more = [...document.querySelectorAll('button')].find((button) =>
      button.ariaLabel?.includes(t('common.showMore'))
    );
    expect(more?.textContent).toContain('+3');
    more?.click();
    expect(shown()).toBe(8);
  });

  it('moves the selected branch in the outline from the mind map', () => {
    const parent = row('a', {});
    const child = { ...row('b', {}), depth: 1 };
    const move = vi.fn();
    dispose = render(
      () => (
        <BlockMindMap
          all={[parent, child]}
          rows={[parent, child]}
          onOpen={() => {}}
          outline={{
            options: (r) => ({
              up: false,
              down: false,
              indent: false,
              outdent: r === child,
            }),
            move,
          }}
        />
      ),
      document.body
    );
    const node = document.querySelector<HTMLElement>('[data-mind-node="b"]');
    expect(
      node?.closest('ul')?.closest('li')?.querySelector('[data-mind-node]')
    ).toBe(document.querySelector('[data-mind-node="a"]'));
    node?.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 'ArrowRight',
        altKey: true,
        bubbles: true,
      })
    );
    expect(move).not.toHaveBeenCalled();
    node?.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 'ArrowLeft',
        altKey: true,
        bubbles: true,
      })
    );
    expect(move).toHaveBeenCalledWith(child, 'outdent');
  });
});
