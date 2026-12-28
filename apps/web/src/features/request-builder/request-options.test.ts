import type { InputAttachmentData } from '@channel/Input/types';
import { clearComposerStorage } from '@core/auth/clear-composer-storage';
import { createRoot, createSignal } from 'solid-js';
import { beforeEach, describe, expect, it } from 'vitest';
import {
  appendRequestCards,
  beforeLibrary,
  requestPack,
} from './core/request-library';
import {
  compileRequestOptions,
  EMPTY_REQUEST_OPTIONS,
  type RequestOptions,
} from './request-options';
import {
  createRequestOptionsDraft,
  requestOptionsKey,
} from './request-options-draft';

const file = { id: 'file-1', name: 'notes.pdf' } as InputAttachmentData;

const compile = (
  options: Partial<RequestOptions>,
  prompt: string,
  extra: { highEffort?: boolean; language?: 'en' | 'ru' } = {}
) =>
  compileRequestOptions(
    { ...EMPTY_REQUEST_OPTIONS, ...options },
    {
      prompt,
      attachments: [file],
      highEffort: extra.highEffort,
      language: extra.language ?? 'en',
    }
  );

describe('compileRequestOptions', () => {
  it('returns the message unchanged without options', () => {
    expect(compile({}, 'Summarize this')).toEqual({
      prompt: 'Summarize this',
      attachments: [file],
    });
    expect(compile({ keep: true, instructions: '   ' }, 'Hi').prompt).toBe(
      'Hi'
    );
  });

  it.each([
    ['table', 'Answer format: a Markdown table.'],
    ['json', 'Answer format: valid JSON only, with no text around it.'],
    [
      'report',
      'Answer format: a structured report with headings and a short summary.',
    ],
  ] as const)('appends the %s format after the message', (format, line) => {
    expect(compile({ format }, 'Compare plans').prompt).toBe(
      `Compare plans\n\n${line}`
    );
  });

  it('appends trimmed instructions before the format, in the interface language', () => {
    expect(
      compile(
        { instructions: '  Cite sources  ', format: 'table' },
        'Compare plans',
        { language: 'ru' }
      ).prompt
    ).toBe(
      'Compare plans\n\nДополнительные инструкции:\nCite sources\n\nФормат ответа: таблица в Markdown.'
    );
  });

  it('sends only the options with a files-only message', () => {
    expect(compile({ format: 'json' }, '').prompt).toBe(
      'Answer format: valid JSON only, with no text around it.'
    );
  });

  it('does not repeat options a restored message already contains', () => {
    const once = compile({ format: 'table' }, 'Compare plans').prompt;
    expect(compile({ format: 'table' }, once).prompt).toBe(once);
    expect(compile({ format: 'table' }, `New text\n\n${once}`).prompt).toBe(
      `New text\n\n${once}`
    );
    expect(compile({ format: 'table' }, `${once}\n\nReview notes`).prompt).toBe(
      `${once}\n\nReview notes`
    );
  });

  it('maps extra effort to the only typed turn option', () => {
    expect(compile({ format: 'table' }, 'Plan', { highEffort: true })).toEqual({
      prompt: 'Plan\n\nAnswer format: a Markdown table.',
      attachments: [file],
      turnOptions: { reasoningEffort: 'high' },
    });
  });
});

/** A draft whose key the test moves; effects run once the root is set up. */
function draftFor(initial?: string) {
  return createRoot((dispose) => {
    const [key, setKey] = createSignal(initial);
    return { draft: createRequestOptionsDraft(key), setKey, dispose };
  });
}

describe('createRequestOptionsDraft', () => {
  beforeEach(() => localStorage.clear());

  it('keeps undo across reopening, but never overwrites a later manual edit', () => {
    const key = requestOptionsKey('chat');
    const first = draftFor(key);
    const pack = requestPack('W013', 'Classify tickets');
    if (!pack) throw new Error('No workflow');
    const instructions = appendRequestCards(
      'My text',
      { prompt: pack.prompt[0] },
      {}
    );
    first.draft.update({ instructions, libraryStart: 7 });
    first.dispose();
    const second = draftFor(key);
    second.draft.update({ format: 'json' });
    const restored = second.draft.options();
    expect(beforeLibrary(restored.instructions, restored.libraryStart)).toBe(
      'My text'
    );
    second.draft.update({ instructions: instructions + ' edited' });
    expect(second.draft.options().libraryStart).toBeUndefined();
    second.dispose();
  });

  it('can undo a second addition after the first one was edited by hand', () => {
    const pack = requestPack('W013', 'Classify tickets');
    if (!pack) throw new Error('No workflow');
    const edited =
      appendRequestCards('My text', { prompt: pack.prompt[0] }, {}) + ' edited';
    const again = appendRequestCards(edited, { metric: pack.metric[0] }, {});
    expect(beforeLibrary(again, edited.length)).toBe(edited);
  });

  it('keeps each chat’s options under its own key', () => {
    const { draft, setKey, dispose } = draftFor(requestOptionsKey('chat-a'));
    draft.update({ format: 'table', keep: true });
    setKey(requestOptionsKey('chat-b'));
    expect(draft.options()).toEqual(EMPTY_REQUEST_OPTIONS);
    setKey(requestOptionsKey('chat-a'));
    expect(draft.options()).toEqual({
      instructions: '',
      format: 'table',
      keep: true,
      template: null,
    });
    draft.clear();
    expect(localStorage.getItem(requestOptionsKey('chat-a'))).toBeNull();
    dispose();
  });

  it('hands options chosen before the chat had an id to that chat', () => {
    const { draft, setKey, dispose } = draftFor();
    draft.update({ instructions: 'Be brief' });
    setKey(requestOptionsKey('new-session'));
    expect(draft.options().instructions).toBe('Be brief');
    expect(
      JSON.parse(localStorage.getItem(requestOptionsKey('new-session')) ?? '')
    ).toMatchObject({ instructions: 'Be brief' });
    dispose();
  });

  it('moves options chosen before a key to that key only once', () => {
    const { draft, setKey, dispose } = draftFor();
    draft.update({ format: 'json' });
    setKey(requestOptionsKey('first'));
    draft.clear();
    setKey(undefined);
    setKey(requestOptionsKey('second'));
    expect(draft.options()).toEqual(EMPTY_REQUEST_OPTIONS);
    expect(localStorage.getItem(requestOptionsKey('second'))).toBeNull();
    dispose();
  });

  it('stops writing options back once logout clears composer storage', () => {
    const { draft, dispose } = draftFor(requestOptionsKey('chat'));
    draft.update({ instructions: 'Private' });
    clearComposerStorage();
    expect(draft.options()).toEqual(EMPTY_REQUEST_OPTIONS);
    draft.update({ instructions: 'Typed during logout' });
    expect(draft.options()).toEqual(EMPTY_REQUEST_OPTIONS);
    expect(localStorage.getItem(requestOptionsKey('chat'))).toBeNull();
    dispose();
  });

  it('carries nothing to a key that arrives after logout', () => {
    const { draft, setKey, dispose } = draftFor();
    clearComposerStorage();
    draft.update({ format: 'table' });
    setKey(requestOptionsKey('late'));
    expect(localStorage.getItem(requestOptionsKey('late'))).toBeNull();
    dispose();
  });

  it('keeps a picked template across a reload after its text is cleared', () => {
    const first = draftFor(requestOptionsKey('chat'));
    first.draft.update({ template: 'extract-data' });
    first.dispose();
    const second = draftFor(requestOptionsKey('chat'));
    expect(second.draft.options().template).toBe('extract-data');
    second.draft.clear();
    expect(localStorage.getItem(requestOptionsKey('chat'))).toBeNull();
    second.dispose();
  });

  it('ignores stored values it does not recognize', () => {
    localStorage.setItem(
      requestOptionsKey('chat'),
      JSON.stringify({
        instructions: 3,
        format: 'xml',
        keep: 'yes',
        template: 'write-poem',
      })
    );
    const { draft, dispose } = draftFor(requestOptionsKey('chat'));
    expect(draft.options()).toEqual(EMPTY_REQUEST_OPTIONS);
    dispose();
  });
});
