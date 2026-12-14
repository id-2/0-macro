import { t } from '@app/lib/i18n';
import {
  type ListEditHistory,
  observeListEdits,
  type RecoveredListEdit,
} from '@core/component/LexicalMarkdown/collaboration/list-edit-recovery';
import { hasListWriter } from '@core/component/LexicalMarkdown/collaboration/list-insertion';
import type { LoroManager } from '@rox-one/collaboration/collab/manager';
import type { MARKDOWN_LORO_SCHEMA } from '@rox-one/lexical-core/markdown-loro-schema';
import { Button } from '@ui';
import { createSignal, For, onCleanup, Show } from 'solid-js';

type Manager = Pick<
  LoroManager<typeof MARKDOWN_LORO_SCHEMA>,
  'doc' | 'onStateChange'
>;

export function ListEditRecovery(props: {
  manager: Manager;
  canReplay?: () => boolean;
}) {
  const [edits, setEdits] = createSignal<RecoveredListEdit[]>([]);
  const manager = props.manager;
  const history: ListEditHistory = new Map();
  const enqueue = (entries: RecoveredListEdit[]) =>
    setEdits((items) => items.concat(entries));
  function observe(doc: Manager['doc']) {
    return observeListEdits(
      doc,
      enqueue,
      () =>
        manager.doc === doc &&
        props.canReplay?.() === true &&
        hasListWriter(manager),
      { history, isCurrent: () => manager.doc === doc }
    );
  }
  let doc = manager.doc;
  let stop = observe(doc);

  // A reset installs a new LoroDoc without toggling initialized.
  const stopManager = manager.onStateChange(() => {
    if (manager.doc === doc) return;
    stop();
    setEdits([]);
    doc = manager.doc;
    stop = observe(doc);
  });
  onCleanup(() => {
    stopManager();
    stop();
    history.clear();
  });

  return (
    <>
      <p role="status" aria-atomic="true" class="sr-only">
        {edits().length
          ? t('markdownEditor.recoveryNotice', { count: edits().length })
          : ''}
      </p>
      <Show when={edits().length > 0}>
        <aside
          aria-label={t('markdownEditor.recoveryTitle')}
          class="ph-no-capture absolute inset-x-3 bottom-3 z-10 mx-auto max-h-[55%] max-w-lg overflow-y-auto overscroll-contain rounded-lg border border-alert/30 bg-surface p-3 text-sm text-ink shadow-md touch:mb-(--mobile-content-inset-bottom) print:hidden"
        >
          <p class="font-medium">{t('markdownEditor.recoveryTitle')}</p>
          <p class="mt-1 text-ink-muted">{t('markdownEditor.recoveryHint')}</p>
          <For each={edits()}>
            {(edit) => {
              const [status, setStatus] = createSignal<
                'copying' | 'copied' | 'failed'
              >();
              const copy = async () => {
                setStatus('copying');
                try {
                  await navigator.clipboard.writeText(edit.local);
                  setStatus('copied');
                } catch {
                  setStatus('failed');
                }
              };
              return (
                <div class="mt-2 border-t border-edge-muted pt-2">
                  <p class="text-xs text-ink-muted">
                    {t('markdownEditor.recoveryLocal')}
                  </p>
                  <p
                    dir="auto"
                    class="mt-1 select-text whitespace-pre-wrap wrap-anywhere"
                  >
                    {edit.local}
                  </p>
                  <p class="mt-2 text-xs text-ink-muted">
                    {t('markdownEditor.recoveryIncoming')}
                  </p>
                  <p
                    dir="auto"
                    class="mt-1 select-text whitespace-pre-wrap wrap-anywhere"
                  >
                    {edit.incoming || t('markdownEditor.recoveryEmpty')}
                  </p>
                  <div class="mt-3 flex flex-wrap items-center gap-2">
                    <Button
                      size="sm"
                      disabled={status() === 'copying'}
                      onClick={copy}
                    >
                      {status() === 'copied'
                        ? t('common.copied')
                        : t('markdownEditor.recoveryCopy')}
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() =>
                        setEdits((items) =>
                          items.filter((item) => item !== edit)
                        )
                      }
                    >
                      {t('markdownEditor.recoveryDismiss')}
                    </Button>
                  </div>
                  <Show when={status() === 'failed'}>
                    <p role="alert" class="mt-2 text-failure-ink">
                      {t('markdownEditor.recoveryFailed')}
                    </p>
                  </Show>
                </div>
              );
            }}
          </For>
        </aside>
      </Show>
    </>
  );
}
