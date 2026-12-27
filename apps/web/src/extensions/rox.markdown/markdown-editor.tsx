// The Markdown file editor: the app's Markdown editor on the document's
// stored file, saved back under the version it was read at. The file is plain
// Markdown other programs read, so it is saved in the external format, and one
// nobody edited keeps its exact text.

import { MarkdownTextarea } from '@core/component/LexicalMarkdown/component/core/MarkdownTextarea';
import { editorStateAsMarkdown } from '@core/component/LexicalMarkdown/utils';
import type { DocumentProviderProps } from '@rox-one/extension-sdk';
import { Button } from '@rox-one/extension-sdk/ui';
import type { LexicalEditor } from 'lexical';
import { createEffect, createResource, createSignal, Show } from 'solid-js';
import { decodeStoredText, splitStoredText } from './stored-text';

type Status = 'idle' | 'saving' | 'saved' | 'conflict' | 'error';
type Note = { text: string; version: number };

export function MarkdownEditor(props: DocumentProviderProps) {
  const t = (key: string) => props.host.ui.t(key);
  const editable = () => props.mode === 'edit';
  // A failed read is a value, not a throw: a throw would unmount the editor
  // and its unsaved draft.
  const [loaded, { refetch }] = createResource(
    async (): Promise<Note | null> => {
      try {
        const { bytes, version } = await props.file.read();
        return { text: decodeStoredText(bytes), version };
      } catch {
        return null;
      }
    }
  );
  // The last file read: it stays on screen while a reload runs or fails.
  const [shown, setShown] = createSignal<Note>();
  const readFailed = () => loaded.state === 'ready' && loaded() === null;
  const [text, setText] = createSignal('');
  const [savedText, setSavedText] = createSignal('');
  const [version, setVersion] = createSignal(0);
  const [dirty, setDirty] = createSignal(false);
  const [status, setStatus] = createSignal<Status>('idle');

  createEffect(() => {
    const note = loaded.state === 'ready' ? loaded() : undefined;
    if (!note) return;
    setShown(note);
    setText(note.text);
    setSavedText(note.text);
    setVersion(note.version);
    setDirty(false);
  });

  const onEdit = (value: string) => {
    // A running reload replaces the editor; an edit now would be lost silently.
    if (!editable() || loaded.loading || value === text()) return;
    setText(value);
    setDirty(value !== savedText());
    if (status() !== 'saving') setStatus('idle');
  };

  const save = async () => {
    if (props.mode !== 'edit' || status() === 'saving' || loaded.loading)
      return;
    if (!dirty()) return;
    setStatus('saving');
    const snapshot = text();
    try {
      const result = await props.file.write(
        new TextEncoder().encode(snapshot),
        version()
      );
      if ('saved' in result) {
        setVersion(result.saved);
        setSavedText(snapshot);
        // An edit made while saving stays unsaved.
        const pending = text() !== snapshot;
        setDirty(pending);
        setStatus(pending ? 'idle' : 'saved');
      } else setStatus('conflict');
    } catch {
      setStatus('error');
    }
  };

  const reload = () => {
    setStatus('idle');
    void refetch();
  };

  return (
    <div class="flex size-full flex-col" data-testid="markdown-provider">
      <div class="flex items-center gap-2 border-b border-edge px-3 py-2 text-sm">
        <span class="truncate font-medium">{props.name}</span>
        <span class="ml-auto text-ink-muted" role="status">
          <Show when={status() === 'saving'}>{t('status_saving')}</Show>
          <Show when={status() === 'saved'}>{t('status_saved')}</Show>
          <Show when={status() === 'error'}>{t('status_error')}</Show>
          <Show when={status() === 'conflict'}>{t('status_conflict')}</Show>
          <Show when={status() === 'idle' && dirty()}>
            {t('status_unsaved')}
          </Show>
          <Show when={shown() && readFailed()}>{t('status_load_error')}</Show>
        </span>
        <Show when={status() === 'conflict' || readFailed()}>
          <Button
            type="button"
            variant="secondary"
            size="sm"
            disabled={loaded.loading}
            onClick={reload}
          >
            {t('action_reload')}
          </Button>
        </Show>
        <Show when={editable()}>
          <Button
            type="button"
            variant="primary"
            size="sm"
            disabled={!dirty() || status() === 'saving' || loaded.loading}
            onClick={() => void save()}
          >
            {t('action_save')}
          </Button>
        </Show>
      </div>
      <Show
        when={shown()}
        keyed
        fallback={
          <p class="p-4 text-ink-muted">
            {readFailed() ? t('status_load_error') : t('status_loading')}
          </p>
        }
      >
        {/* Each successful read remounts the editor on that file's text. */}
        {(note) => {
          const { frontMatter, body, ending } = splitStoredText(note.text);
          let opened: string | undefined;
          const onChange = (_value: string, editor?: LexicalEditor) => {
            if (!editor) return;
            const edited = editorStateAsMarkdown(editor, 'external');
            onEdit(
              edited === opened ? note.text : frontMatter + edited + ending
            );
          };
          return (
            <div class="min-h-0 flex-1 overflow-auto px-6 py-4">
              <Show when={frontMatter}>
                <pre class="mb-4 whitespace-pre-wrap text-sm text-ink-muted">
                  {frontMatter.trimEnd()}
                </pre>
              </Show>
              <MarkdownTextarea
                initialValue={body}
                editable={editable}
                onInitialized={(editor) => {
                  opened = editorStateAsMarkdown(editor, 'external');
                }}
                onChange={onChange}
                domRef={(element) =>
                  element.setAttribute('aria-label', props.name)
                }
              />
            </div>
          );
        }}
      </Show>
    </div>
  );
}
