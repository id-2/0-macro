// The Open Design deck editor: the deck in a sandboxed frame with the Open
// Design edit bridge, saved back to the document under its version.

import type { DocumentProviderProps } from '@rox-one/extension-sdk';
import {
  createEffect,
  createMemo,
  createResource,
  createSignal,
  onCleanup,
  Show,
} from 'solid-js';
import { applyTextCommit, buildDeckSrcdoc, textCommitOf } from './deck-source';

type Status = 'idle' | 'saving' | 'saved' | 'conflict' | 'error';

/** The file name an HTML export gets: the document name with one `.html`. */
export function exportFileName(name: string): string {
  const base = name.replace(/\.(oddeck|html?)$/i, '').trim() || 'deck';
  return `${base}.html`;
}

export function DeckEditor(props: DocumentProviderProps) {
  const t = (key: string) => props.host.ui.t(key);
  const editable = () => props.mode === 'edit';
  const [loaded, { refetch }] = createResource(async () => {
    const { bytes, version } = await props.file.read();
    return { source: new TextDecoder().decode(bytes), version };
  });
  const [source, setSource] = createSignal('');
  const [version, setVersion] = createSignal(0);
  const [dirty, setDirty] = createSignal(false);
  const [status, setStatus] = createSignal<Status>('idle');
  let frame: HTMLIFrameElement | undefined;

  createEffect(() => {
    const deck = loaded();
    if (!deck) return;
    setSource(deck.source);
    setVersion(deck.version);
    setDirty(false);
  });
  // The frame keeps its own edits; it reloads only when a new version is read.
  const srcdoc = createMemo(() => {
    const deck = loaded();
    return deck && buildDeckSrcdoc(deck.source, editable());
  });

  const onMessage = (event: MessageEvent) => {
    if (!editable() || !frame || event.source !== frame.contentWindow) return;
    const commit = textCommitOf(event.data);
    if (!commit) return;
    const next = applyTextCommit(source(), commit);
    if (next === undefined || next === source()) return;
    setSource(next);
    setDirty(true);
    setStatus('idle');
  };
  window.addEventListener('message', onMessage);
  onCleanup(() => window.removeEventListener('message', onMessage));

  const save = async () => {
    if (props.mode !== 'edit' || !dirty()) return;
    setStatus('saving');
    try {
      const result = await props.file.write(
        new TextEncoder().encode(source()),
        version()
      );
      if ('saved' in result) {
        setVersion(result.saved);
        setDirty(false);
        setStatus('saved');
      } else setStatus('conflict');
    } catch {
      setStatus('error');
    }
  };

  const reload = () => {
    setStatus('idle');
    void refetch();
  };

  const exportHtml = () => {
    const url = URL.createObjectURL(
      new Blob([source()], { type: 'text/html;charset=utf-8' })
    );
    const link = document.createElement('a');
    link.href = url;
    link.download = exportFileName(props.name);
    link.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div class="flex size-full flex-col" data-testid="open-design-deck">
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
        </span>
        <Show when={status() === 'conflict'}>
          <button type="button" class="underline" onClick={reload}>
            {t('action_reload')}
          </button>
        </Show>
        <Show when={props.capabilities.includes('export')}>
          <button
            type="button"
            class="underline"
            disabled={!loaded()}
            onClick={exportHtml}
          >
            {t('action_export_html')}
          </button>
        </Show>
        <Show when={editable()}>
          <button
            type="button"
            class="font-medium underline disabled:opacity-50"
            disabled={!dirty() || status() === 'saving'}
            onClick={() => void save()}
          >
            {t('action_save')}
          </button>
        </Show>
      </div>
      <Show
        when={srcdoc()}
        fallback={
          <p class="p-4 text-ink-muted">
            {loaded.error ? t('status_load_error') : t('status_loading')}
          </p>
        }
      >
        {(doc) => (
          // No allow-same-origin: deck scripts run in an opaque origin and
          // cannot reach the Rox session, storage or this page.
          <iframe
            ref={frame}
            class="min-h-0 flex-1 border-0 bg-white"
            title={props.name}
            sandbox="allow-scripts"
            srcdoc={doc()}
          />
        )}
      </Show>
    </div>
  );
}
