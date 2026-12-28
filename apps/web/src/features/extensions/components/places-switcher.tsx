import { type TranslationKey, t } from '@app/lib/i18n';
import { Badge, Button, Select } from '@ui';
import { For, Show } from 'solid-js';
import type { SlotHolderEntry } from '../core/types';

const PLACE_KEYS: Record<string, TranslationKey> = {
  'chat-code-block': 'extensions.place_codeBlock',
  'document-preview': 'extensions.place_documentPreview',
  'task-card': 'extensions.place_taskCard',
  'tool-result-view': 'extensions.place_toolResult',
  'message-directive': 'extensions.place_messageDirective',
  'diff-renderer': 'extensions.place_diff',
  'pending-interaction': 'extensions.place_pendingInteraction',
  'provider-icon': 'extensions.place_providerIcon',
};

/** The place in words, with the file type or name it is narrowed to. */
function placeLabel(entry: SlotHolderEntry): string {
  const key = PLACE_KEYS[entry.slotId];
  if (!key) return entry.holderKey;
  return entry.qualifier ? `${t(key)} (${entry.qualifier})` : t(key);
}

type ChoiceOption = {
  value: string;
  label: string;
};

/**
 * Exclusive UI slot holder switcher for the Installed tab (U14).
 * Lets a person pick `auto`, `builtin`, or an enabled candidate package.
 */
export function PlacesSwitcher(props: {
  entries: SlotHolderEntry[];
  busyKey?: string;
  onChange: (slotId: string, qualifier: string, choice: string) => void;
}) {
  function optionsFor(entry: SlotHolderEntry): ChoiceOption[] {
    return [
      { value: 'auto', label: t('extensions.placesChoiceAuto') },
      { value: 'builtin', label: t('extensions.placesChoiceBuiltin') },
      ...entry.candidates.map((candidate) => ({
        value: candidate,
        label: entry.names?.[candidate] ?? candidate,
      })),
    ];
  }

  return (
    <Show when={props.entries.length > 0}>
      <section
        aria-labelledby="places-switcher-title"
        class="mt-4 flex flex-col gap-3 rounded-2xl border border-edge-muted bg-surface p-4"
        data-section="places"
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 id="places-switcher-title" class="text-sm font-semibold text-ink">
            {t('extensions.placesTitle')}
          </h2>
          <Badge size="xs" variant="secondary">
            {String(props.entries.length)}
          </Badge>
        </div>
        <p class="text-xs text-ink-muted">{t('extensions.placesSubtitle')}</p>
        <ul class="flex flex-col divide-y divide-divider">
          <For each={props.entries}>
            {(entry) => {
              const options = () => optionsFor(entry);
              const selected = () =>
                options().find((opt) => opt.value === entry.choice) ??
                options()[0];
              return (
                <li
                  class="flex flex-wrap items-center gap-3 py-2"
                  data-slot-holder={entry.holderKey}
                >
                  <div class="min-w-0 flex-1">
                    <p class="text-sm font-medium text-ink wrap-anywhere">
                      {placeLabel(entry)}
                    </p>
                    <p class="text-xs text-ink-muted">
                      {entry.winner
                        ? t('extensions.placesWinner', {
                            name: entry.names?.[entry.winner] ?? entry.winner,
                          })
                        : t('extensions.placesChoiceBuiltin')}
                    </p>
                  </div>
                  <div class="w-48">
                    <Select<ChoiceOption>
                      options={options()}
                      optionValue="value"
                      optionTextValue="label"
                      value={selected()}
                      disabled={props.busyKey === entry.holderKey}
                      onChange={(next) => {
                        if (!next || next.value === entry.choice) return;
                        props.onChange(
                          entry.slotId,
                          entry.qualifier,
                          next.value
                        );
                      }}
                      aria-label={t('extensions.placesChoiceLabel', {
                        slot: placeLabel(entry),
                      })}
                    >
                      <Select.Trigger>
                        <Select.Value<ChoiceOption>>
                          {(state) => state.selectedOption()?.label ?? ''}
                        </Select.Value>
                        <Select.Icon />
                      </Select.Trigger>
                      <Select.Content>
                        <Select.Listbox />
                      </Select.Content>
                    </Select>
                  </div>
                  <Show when={entry.choice !== 'auto'}>
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      disabled={props.busyKey === entry.holderKey}
                      onClick={() =>
                        props.onChange(entry.slotId, entry.qualifier, 'auto')
                      }
                    >
                      {t('extensions.placesResetAuto')}
                    </Button>
                  </Show>
                </li>
              );
            }}
          </For>
        </ul>
      </section>
    </Show>
  );
}
