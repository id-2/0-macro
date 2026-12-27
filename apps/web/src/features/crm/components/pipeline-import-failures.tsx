import { formatLocale, t } from '@app/lib/i18n';
import { For, Show } from 'solid-js';

/** Rejected entries remain identifiable without discarding successful imports. */
export function PipelineImportFailures(props: {
  addLabel: string;
  failures?: { entry: number; key: string; reason: string }[];
}) {
  return (
    <Show when={props.failures?.length}>
      <div class="text-sm" role="alert">
        <p>
          {t('crmExtra.importFailures', {
            count: props.failures?.length.toLocaleString(formatLocale()) ?? '',
            action: props.addLabel,
          })}
        </p>
        <ul class="mt-2 max-h-48 overflow-y-auto space-y-1 text-failure">
          <For each={props.failures}>
            {(failure) => (
              <li>
                {t('crmExtra.importFailure', {
                  entry: failure.entry,
                  key: failure.key,
                  reason: failure.reason,
                })}
              </li>
            )}
          </For>
        </ul>
      </div>
    </Show>
  );
}
