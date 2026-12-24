import type { Host, ObjectRef } from '@rox-one/extension-sdk';
import { fireEvent, render, waitFor } from '@solidjs/testing-library';
import { describe, expect, it, vi } from 'vitest';
import { DeckCard, TemplatePickerCard } from './chat';
import { loadTemplateDeck } from './templates';

function fakeHost() {
  // Host.storage as the SDK: values with revisions, a conditional set.
  const stored = new Map<string, { value: unknown; revision: number }>();
  const openBeside = vi.fn(async () => {});
  const create = vi.fn(
    async (request: {
      name: string;
      fileType: string;
      bytes: Uint8Array;
    }): Promise<ObjectRef<'document'>> => ({
      type: 'document',
      id: 'doc-1',
      title: request.name,
    })
  );
  const host = {
    ui: { t: (key: string) => key, openBeside },
    storage: {
      get: async (key: string) => stored.get(key),
      set: async (
        key: string,
        value: unknown,
        options?: { ifRevision?: number }
      ) => {
        const current = stored.get(key)?.revision ?? 0;
        if (
          options?.ifRevision !== undefined &&
          options.ifRevision !== current
        ) {
          throw new Error('invalid_input');
        }
        stored.set(key, { value, revision: current + 1 });
        return { revision: current + 1 };
      },
    },
    documents: { create },
  } as unknown as Host;
  return { host, openBeside, create };
}

const session: ObjectRef = { type: 'agent-session', id: 's-1', title: '' };
const deckRef = { type: 'document', id: 'doc-1', title: 'Q3 plan' };
// The host hands a server tool's result as `{ text, data }`.
const created = {
  text: 'created',
  data: { templateId: 'zhangzara-coral', title: 'Q3 plan' },
};

describe('TemplatePickerCard', () => {
  it('sends exactly one answer with the template id and the topic', async () => {
    const { host } = fakeHost();
    const submit = vi.fn(async () => {});
    const view = render(() => (
      <TemplatePickerCard
        host={host}
        callId="call-1"
        result={{ text: 'shown', data: { topic: 'Coffee' } }}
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
  it('creates the deck once, opens it beside the chat once, then on request', async () => {
    const { host, openBeside, create } = fakeHost();
    const submit = vi.fn(async (_answer: { documentId: string }) => {});
    const first = render(() => (
      <DeckCard
        host={host}
        callId="c"
        result={created}
        target={session}
        submit={submit}
      />
    ));
    await waitFor(() => expect(submit).toHaveBeenCalledTimes(1), {
      timeout: 30_000,
    });
    expect(submit).toHaveBeenCalledWith({ documentId: deckRef.id });
    expect(openBeside).toHaveBeenCalledTimes(1);
    expect(openBeside).toHaveBeenCalledWith(deckRef, session);
    expect(create).toHaveBeenCalledTimes(1);
    const request = create.mock.calls[0]![0];
    expect(request.name).toBe('Q3 plan');
    expect(request.fileType).toBe('oddeck');
    expect(new TextDecoder().decode(request.bytes)).toBe(
      await loadTemplateDeck('zhangzara-coral')
    );
    first.unmount();

    // Shown again after the person closed the editor: same deck, stays closed.
    const again = render(() => (
      <DeckCard
        host={host}
        callId="c"
        result={created}
        target={session}
        submit={submit}
      />
    ));
    const button = await waitFor(() =>
      again.getByRole('button', { name: 'card_open_editor' })
    );
    expect(create).toHaveBeenCalledTimes(1);
    expect(openBeside).toHaveBeenCalledTimes(1);
    expect(submit).toHaveBeenCalledTimes(1);

    fireEvent.click(button);
    await waitFor(() => expect(openBeside).toHaveBeenCalledTimes(2));
    expect(openBeside).toHaveBeenLastCalledWith(deckRef, session);
  }, 60_000);

  it('makes one deck when two cards of the same call show at once', async () => {
    const { host, openBeside, create } = fakeHost();
    const views = [1, 2].map(() =>
      render(() => (
        <DeckCard host={host} callId="c" result={created} target={session} />
      ))
    );
    for (const view of views) {
      await waitFor(
        () => view.getByRole('button', { name: 'card_open_editor' }),
        { timeout: 30_000 }
      );
    }
    expect(create).toHaveBeenCalledTimes(1);
    expect(openBeside).toHaveBeenCalledTimes(1);
  }, 60_000);

  it('reports a deck it could not create', async () => {
    const { host, create } = fakeHost();
    create.mockRejectedValueOnce(new Error('upload failed'));
    const view = render(() => (
      <DeckCard host={host} callId="c" result={created} target={session} />
    ));
    await waitFor(
      () => expect(view.getByText('card_create_failed')).toBeTruthy(),
      { timeout: 30_000 }
    );
  }, 60_000);
});
