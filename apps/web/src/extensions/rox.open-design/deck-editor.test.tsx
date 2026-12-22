import type {
  DocumentFileWrite,
  DocumentProviderProps,
  Host,
} from '@rox-one/extension-sdk';
import {
  fireEvent,
  type RenderResult,
  render,
  waitFor,
} from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import { DeckEditor, exportFileName } from './deck-editor';
import { annotateSourcePaths } from './deck-source';

const DECK =
  '<!doctype html><html><head><title>Deck</title></head><body><section><h1>Old title</h1></section></body></html>';
const h1Id = /<h1 data-od-source-path="([^"]+)"/.exec(
  annotateSourcePaths(DECK)
)?.[1] as string;

const host = { ui: { t: (key: string) => key } } as unknown as Host;

function renderEditor(
  write: (bytes: Uint8Array, v: number) => Promise<DocumentFileWrite>
) {
  const props = {
    host,
    target: { type: 'document', id: 'doc-1', title: 'Pitch.oddeck' },
    name: 'Pitch.oddeck',
    format: { fileType: 'oddeck', version: 1 },
    capabilities: ['preview', 'edit', 'export'],
    mode: 'edit',
    file: {
      read: async () => ({
        bytes: new TextEncoder().encode(DECK).buffer as ArrayBuffer,
        version: 7,
      }),
      write,
    },
  } as unknown as DocumentProviderProps;
  return render(() => <DeckEditor {...props} />);
}

async function commitText(view: RenderResult, value: string) {
  const frame = (await view.findByTitle('Pitch.oddeck')) as HTMLIFrameElement;
  expect(frame.getAttribute('sandbox')).toBe('allow-scripts');
  window.dispatchEvent(
    new MessageEvent('message', {
      data: { type: 'od-edit-text-commit', id: h1Id, value },
      source: frame.contentWindow,
    })
  );
}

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
