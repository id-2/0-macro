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
import {
  applyTextCommit,
  buildDeckSrcdoc,
  textCommitOf,
  textSessionOf,
} from './deck-source';

type Status = 'idle' | 'saving' | 'saved' | 'conflict' | 'error';
type Deck = { source: string; version: number };

/** How long Save waits for the frame to close an open text edit. */
const FINISH_TIMEOUT_MS = 1000;

/** The file name an HTML export gets: the document name with one `.html`. */
export function exportFileName(name: string): string {
  const base = name.replace(/\.(oddeck|html?)$/i, '').trim() || 'deck';
  return `${base}.html`;
}

export function DeckEditor(props: DocumentProviderProps) {
  const t = (key: string) => props.host.ui.t(key);
  const editable = () => props.mode === 'edit';
  // A failed read is a value, not a throw: a throw would unmount the editor
  // and its unsaved draft.
  const [loaded, { refetch }] = createResource(
    async (): Promise<Deck | null> => {
      try {
        const { bytes, version } = await props.file.read();
        return { source: new TextDecoder().decode(bytes), version };
      } catch {
        return null;
      }
    }
  );
  // The last deck read: it stays on screen while a reload runs or fails.
  const [shown, setShown] = createSignal<Deck>();
  const readFailed = () => loaded.state === 'ready' && loaded() === null;
  const [source, setSource] = createSignal('');
  const [version, setVersion] = createSignal(0);
  const [dirty, setDirty] = createSignal(false);
  const [textOpen, setTextOpen] = createSignal(false);
  const [status, setStatus] = createSignal<Status>('idle');
  let frame: HTMLIFrameElement | undefined;
  let textClosed: (() => void) | undefined;

  createEffect(() => {
    const deck = loaded.state === 'ready' ? loaded() : undefined;
    if (!deck) return;
    setShown(deck);
    setSource(deck.source);
    setVersion(deck.version);
    setDirty(false);
    setTextOpen(false);
  });
  // The frame keeps its own edits; each successful read remounts it, even
  // with the same HTML, so the frame never shows edits the draft dropped.
  const srcdoc = createMemo(() => {
    const deck = shown();
    return deck && { html: buildDeckSrcdoc(deck.source, editable()) };
  });

  const onMessage = (event: MessageEvent) => {
    if (!editable() || !frame || event.source !== frame.contentWindow) return;
    // A running reload replaces the frame; an edit now would be lost silently.
    if (loaded.loading) return;
    const session = textSessionOf(event.data);
    if (session !== undefined) {
      setTextOpen(session);
      if (!session) textClosed?.();
      return;
    }
    const commit = textCommitOf(event.data);
    if (!commit) return;
    const next = applyTextCommit(source(), commit);
    if (next === undefined || next === source()) return;
    setSource(next);
    setDirty(true);
    if (status() !== 'saving') setStatus('idle');
  };
  window.addEventListener('message', onMessage);
  onCleanup(() => window.removeEventListener('message', onMessage));

  // Commits the text being typed, so Save includes it. False when the frame
  // did not close the edit in time. The executor form keeps browsers without
  // `Promise.withResolvers` (Safari before 17.4) working.
  const finishTextEdit = () =>
    new Promise<boolean>((resolve) => {
      const timer = setTimeout(() => {
        textClosed = undefined;
        resolve(false);
      }, FINISH_TIMEOUT_MS);
      textClosed = () => {
        clearTimeout(timer);
        textClosed = undefined;
        resolve(true);
      };
      frame?.contentWindow?.postMessage(
        { type: 'od-edit-text-finish', commit: true },
        '*'
      );
    });

  const save = async () => {
    if (props.mode !== 'edit' || status() === 'saving' || loaded.loading)
      return;
    setStatus('saving');
    // Without the closed edit the save would miss the typed text: keep the
    // draft and let the person save again.
    if (textOpen() && !(await finishTextEdit())) {
      setStatus('error');
      return;
    }
    const snapshot = source();
    if (!dirty()) {
      setStatus('idle');
      return;
    }
    try {
      const result = await props.file.write(
        new TextEncoder().encode(snapshot),
        version()
      );
      if ('saved' in result) {
        setVersion(result.saved);
        // An edit made while saving stays unsaved.
        const pending = source() !== snapshot;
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
          <Show when={shown() && readFailed()}>{t('status_load_error')}</Show>
        </span>
        <Show when={status() === 'conflict' || readFailed()}>
          <button
            type="button"
            class="underline"
            disabled={loaded.loading}
            onClick={reload}
          >
            {t('action_reload')}
          </button>
        </Show>
        <Show when={props.capabilities.includes('export')}>
          <button
            type="button"
            class="underline"
            disabled={!srcdoc()}
            onClick={exportHtml}
          >
            {t('action_export_html')}
          </button>
        </Show>
        <Show when={editable()}>
          <button
            type="button"
            class="font-medium underline disabled:opacity-50"
            disabled={
              !(dirty() || textOpen()) ||
              status() === 'saving' ||
              loaded.loading
            }
            onClick={() => void save()}
          >
            {t('action_save')}
          </button>
        </Show>
      </div>
      <Show
        when={srcdoc()}
        keyed
        fallback={
          <p class="p-4 text-ink-muted">
            {readFailed() ? t('status_load_error') : t('status_loading')}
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
            srcdoc={doc.html}
          />
        )}
      </Show>
    </div>
  );
}
