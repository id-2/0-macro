import { t } from '@app/lib/i18n';
import type { TransformTarget } from '@rox-one/extension-sdk';
import { createMemo, createSignal, For, Show } from 'solid-js';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import {
  applyTransforms,
  type FieldReader,
  type TransformView,
} from '../primitives/transforms';

// Lists whose hidden items the user chose to see. Lives until the tab closes.
const [shown, setShown] = createSignal<ReadonlySet<TransformTarget>>(new Set());

/**
 * The display of one host list after the enabled `contentTransform`
 * contributions. Without a host or with the surfaces flag off it is the
 * input, unchanged.
 */
export function useContentTransform<T>(input: {
  target: TransformTarget;
  items: () => readonly T[];
  idOf: (item: T) => string;
  read: FieldReader<T>;
}): () => TransformView<T> {
  const host = useOptionalExtensionHost();
  return createMemo(() => {
    const items = input.items();
    const rows = host?.slots.transformRowsFor(input.target) ?? [];
    if (!host || rows.length === 0) {
      return { items: [...items], hidden: [], decoration: () => undefined };
    }
    return applyTransforms({
      rows,
      items,
      idOf: input.idOf,
      read: input.read,
      translate: (row, labelKey) => host.translate(row.key, labelKey),
      showHidden: shown().has(input.target),
      onViolation: (key) =>
        queueMicrotask(() =>
          host.slots.reportSlotError(
            key,
            new Error('contentTransform broke the id contract'),
            'CONTRACT_VIOLATION'
          )
        ),
    });
  });
}

/** "Hidden N, <package>" with a Show button for the rest of the tab session. */
export function TransformHiddenNotice(props: {
  target: TransformTarget;
  view: TransformView<unknown>;
}) {
  return (
    <Show when={props.view.hidden.length > 0}>
      <div
        class="flex items-center gap-2 px-2 py-1 text-xs text-ink-muted"
        data-transform-hidden={props.target}
      >
        <For each={props.view.hidden}>
          {(entry) => (
            <span>
              {t('extensionHost.transformHidden', {
                count: entry.count,
                name: entry.packageId,
              })}
            </span>
          )}
        </For>
        <button
          type="button"
          class="underline"
          onClick={() =>
            setShown((current) => new Set([...current, props.target]))
          }
        >
          {t('extensionHost.transformShow')}
        </button>
      </div>
    </Show>
  );
}
