import type {
  DocumentFileWrite,
  DocumentProviderProps,
  Host,
} from '@rox-one/extension-sdk';
import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import { DeckEditor, exportFileName } from './deck-editor';
import { annotateSourcePaths } from './deck-source';

const DECK =
  '<!doctype html><html><head><title>Deck</title></head><body><section><h1>Old title</h1></section></body></html>';
const h1Id = /<h1 data-od-source-path="([^"]+)"/.exec(
  annotateSourcePaths(DECK)
)?.[1] as string;

const host = { ui: { t: (key: string) => key } } as unknown as Host;

const readDeck = async () => ({
  bytes: new TextEncoder().encode(DECK).buffer as ArrayBuffer,
  version: 7,
});

function renderEditor(
  write: (bytes: Uint8Array, v: number) => Promise<DocumentFileWrite>,
  read: () => Promise<{ bytes: ArrayBuffer; version: number }> = readDeck
) {
  const props = {
    host,
    target: { type: 'document', id: 'doc-1', title: 'Pitch.oddeck' },
    name: 'Pitch.oddeck',
    format: { fileType: 'oddeck', version: 1 },
    capabilities: ['preview', 'edit', 'export'],
    mode: 'edit',
    file: { read, write },
  } as unknown as DocumentProviderProps;
  return render(() => <DeckEditor {...props} />);
}

/** The part of a rendered view the frame helpers use. */
type View = { findByTitle(title: string): Promise<HTMLElement> };

async function fromFrame(view: View, data: unknown) {
  const frame = (await view.findByTitle('Pitch.oddeck')) as HTMLIFrameElement;
  expect(frame.getAttribute('sandbox')).toBe('allow-scripts');
  window.dispatchEvent(
    new MessageEvent('message', { data, source: frame.contentWindow })
  );
  return frame;
}

const commitText = (view: View, value: string) =>
  fromFrame(view, { type: 'od-edit-text-commit', id: h1Id, value });

const decode = (call: unknown) =>
  new TextDecoder().decode((call as [Uint8Array])[0]);

describe('Open Design deck editor', () => {
  it('saves a frame text edit under the version it read', async () => {
    const write = vi.fn(async () => ({ saved: 8 }));
    const view = renderEditor(write);
    await commitText(view, 'New title');
    fireEvent.click(view.getByText('action_save'));
    await view.findByText('status_saved');
    const [bytes, expected] = write.mock.calls[0] as unknown as [
      Uint8Array,
      number,
    ];
    expect(expected).toBe(7);
    const saved = new TextDecoder().decode(bytes);
    expect(saved).toContain('<h1>New title</h1>');
    expect(saved).not.toContain('data-od-');
  });

  it('keeps an edit made while saving unsaved', async () => {
    const { promise, resolve } = Promise.withResolvers<DocumentFileWrite>();
    const write = vi.fn(() => promise);
    const view = renderEditor(write);
    await commitText(view, 'First');
    fireEvent.click(view.getByText('action_save'));
    await waitFor(() => expect(write).toHaveBeenCalledTimes(1));
    await commitText(view, 'Second');
    resolve({ saved: 8 });
    expect(await view.findByText('status_unsaved')).toBeTruthy();
    expect(decode(write.mock.calls[0])).toContain('<h1>First</h1>');
  });

  it('closes an open text edit before saving, so the typed text is saved', async () => {
    const write = vi.fn(async () => ({ saved: 8 }));
    const view = renderEditor(write);
    const frame = await fromFrame(view, {
      type: 'od-edit-text-session',
      id: h1Id,
      active: true,
    });
    // The bridge answers the finish request with the commit, then the closed session.
    const post = vi
      .spyOn(frame.contentWindow as Window, 'postMessage')
      .mockImplementation(() => {
        void commitText(view, 'Typed');
        void fromFrame(view, {
          type: 'od-edit-text-session',
          id: h1Id,
          active: false,
        });
      });
    fireEvent.click(view.getByText('action_save'));
    await view.findByText('status_saved');
    expect(post.mock.calls[0]?.[0]).toEqual({
      type: 'od-edit-text-finish',
      commit: true,
    });
    expect(decode(write.mock.calls[0])).toContain('<h1>Typed</h1>');
  });

  it('does not save when the frame leaves the text edit open', async () => {
    const write = vi.fn(async () => ({ saved: 8 }));
    const view = renderEditor(write);
    await fromFrame(view, {
      type: 'od-edit-text-session',
      id: h1Id,
      active: true,
    });
    fireEvent.click(view.getByText('action_save'));
    expect(
      await view.findByText('status_error', undefined, { timeout: 3000 })
    ).toBeTruthy();
    expect(write).not.toHaveBeenCalled();
  });

  it('offers a reload instead of unmounting when the deck cannot be read', async () => {
    const view = renderEditor(
      async () => ({ saved: 8 }),
      async () => {
        throw new Error('offline');
      }
    );
    expect(await view.findByText('status_load_error')).toBeTruthy();
    expect(view.getByText('action_reload')).toBeTruthy();
  });

  it('reports a conflict instead of overwriting a newer save', async () => {
    const view = renderEditor(async () => ({ conflict: 9 }));
    await commitText(view, 'Mine');
    fireEvent.click(view.getByText('action_save'));
    expect(await view.findByText('status_conflict')).toBeTruthy();
    expect(view.getByText('action_reload')).toBeTruthy();
  });

  it('ignores messages that do not come from the deck frame', async () => {
    const write = vi.fn(async () => ({ saved: 8 }));
    const view = renderEditor(write);
    await view.findByTitle('Pitch.oddeck');
    window.dispatchEvent(
      new MessageEvent('message', {
        data: { type: 'od-edit-text-commit', id: h1Id, value: 'Injected' },
      })
    );
    await waitFor(() =>
      expect(
        (view.getByText('action_save') as HTMLButtonElement).disabled
      ).toBe(true)
    );
  });

  it('names the HTML export after the document', () => {
    expect(exportFileName('Pitch.oddeck')).toBe('Pitch.html');
    expect(exportFileName('Q3 review')).toBe('Q3 review.html');
  });
});
