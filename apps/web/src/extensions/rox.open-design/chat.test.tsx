import type { Host, ObjectRef } from '@rox-one/extension-sdk';
import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import {
  type ChooseResult,
  DeckCard,
  type DeckResult,
  TemplatePickerCard,
  toolChooseTemplate,
  toolCreateDeck,
} from './chat';
import { loadTemplateDeck } from './templates';

function fakeHost(overrides: Partial<Record<string, unknown>> = {}) {
  const stored = new Map<string, unknown>();
  const openBeside = vi.fn(async () => {});
  const create = vi.fn(
    async (request: { name: string }): Promise<ObjectRef<'document'>> => ({
      type: 'document',
      id: 'doc-1',
      title: request.name,
    })
  );
  const host = {
    ui: { t: (key: string) => key, openBeside },
    storage: {
      get: async (key: string) => stored.get(key),
      set: async (key: string, value: unknown) => {
        stored.set(key, value);
      },
    },
    documents: { create },
    ...overrides,
  } as unknown as Host;
  return { host, openBeside, create, stored };
}

const call = <I,>(input: I, callId = 'call-1') => ({
  callId,
  input,
  signal: new AbortController().signal,
});

const session: ObjectRef = { type: 'agent-session', id: 's-1', title: '' };

describe('create-deck', () => {
  it('creates one oddeck document from the template, also when repeated', async () => {
    const { host, create } = fakeHost();
    const input = { templateId: 'zhangzara-coral', title: 'Q3 plan' };
    const first = await toolCreateDeck(host, call(input));
    const again = await toolCreateDeck(host, call(input));
    expect(first).toEqual({
      documentId: 'doc-1',
      name: 'Q3 plan',
      templateId: 'zhangzara-coral',
    });
    expect(again).toEqual(first);
    expect(create).toHaveBeenCalledTimes(1);
    const request = create.mock.calls[0]![0] as {
      fileType: string;
      bytes: Uint8Array;
    };
    expect(request.fileType).toBe('oddeck');
    expect(new TextDecoder().decode(request.bytes)).toBe(
      await loadTemplateDeck('zhangzara-coral')
    );
  }, 60_000);

  it('refuses an unknown template without creating anything', async () => {
    const { host, create } = fakeHost();
    await expect(
      toolCreateDeck(host, call({ templateId: 'nope', title: 'X' }))
    ).rejects.toThrow('unknown template');
    expect(create).not.toHaveBeenCalled();
  });
});

describe('TemplatePickerCard', () => {
  it('sends exactly one answer with the template id and the topic', async () => {
    const { host } = fakeHost();
    const result = await toolChooseTemplate(host, call({ topic: 'Coffee' }));
    const submit = vi.fn(async () => {});
    const view = render(() => (
      <TemplatePickerCard
        host={host}
        callId="call-1"
        result={result as ChooseResult}
        submit={submit}
      />
    ));
    fireEvent.click(view.getByText('Coral'));
    const use = view.getByRole('button', {
      name: 'gallery_use',
    }) as HTMLButtonElement;
    await waitFor(() => expect(use.disabled).toBe(false), { timeout: 30_000 });
    fireEvent.click(use);
    await waitFor(() => expect(view.getByRole('status')).toBeTruthy());
    expect(submit).toHaveBeenCalledTimes(1);
    expect(submit).toHaveBeenCalledWith({
      templateId: 'zhangzara-coral',
      topic: 'Coffee',
    });
  }, 60_000);
});

describe('DeckCard', () => {
  const deck: DeckResult = {
    documentId: 'doc-1',
    name: 'Q3 plan',
    templateId: 'zhangzara-coral',
  };
  const ref = { type: 'document', id: 'doc-1', title: 'Q3 plan' };

  it('opens the deck beside the chat once, then only on request', async () => {
    const { host, openBeside } = fakeHost();
    const first = render(() => (
      <DeckCard host={host} callId="c" result={deck} target={session} />
    ));
    await waitFor(() => expect(openBeside).toHaveBeenCalledTimes(1));
    expect(openBeside).toHaveBeenCalledWith(ref, session);
    first.unmount();

    // Shown again (the person closed the editor): it stays closed.
    const again = render(() => (
      <DeckCard host={host} callId="c" result={deck} target={session} />
    ));
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(openBeside).toHaveBeenCalledTimes(1);

    fireEvent.click(again.getByRole('button', { name: 'card_open_editor' }));
    await waitFor(() => expect(openBeside).toHaveBeenCalledTimes(2));
    expect(openBeside).toHaveBeenLastCalledWith(ref, session);
  });
});
