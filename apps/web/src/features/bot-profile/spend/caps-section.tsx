import { SettingsSection } from '@app/features/settings/primitives';
import {
  formatMicros,
  microsToInput,
  parseDollars,
} from '@app/features/usage/core/bot-limit';
import { formatLocale, t } from '@app/lib/i18n';
import { createSignal, createUniqueId } from 'solid-js';
import { SaveForm } from '../components/save-form';
import type { SpendSource } from '../context/bot-profile-context';
import type { SpendLimit } from './spend';

function CapField(props: {
  label: string;
  hint: string;
  value: string;
  invalid: boolean;
  disabled: boolean;
  onInput(value: string): void;
}) {
  const id = createUniqueId();

  return (
    <div class="grid min-w-0 flex-1 basis-52 content-start gap-1">
      <label for={id} class="text-sm font-medium text-ink">
        {props.label}
      </label>
      <input
        id={id}
        type="text"
        inputmode="decimal"
        autocomplete="off"
        class="settings-input w-full"
        value={props.value}
        disabled={props.disabled}
        aria-invalid={props.invalid}
        aria-describedby={`${id}-hint`}
        onInput={(event) => props.onInput(event.currentTarget.value)}
      />
      <span id={`${id}-hint`} class="text-xs text-ink-muted">
        {props.hint}
      </span>
    </div>
  );
}

/** What the bot may spend in a day and in one run. */
export function CapsSection(props: { limit: SpendLimit; source: SpendSource }) {
  const saved = () => props.limit.bot.caps;
  // Undefined follows what is saved, so a change made elsewhere shows.
  const [dailyDraft, setDaily] = createSignal<string>();
  const [runDraft, setRun] = createSignal<string>();
  const daily = () => dailyDraft() ?? microsToInput(saved().dailyMicros);
  const run = () => runDraft() ?? microsToInput(saved().runMicros);
  const dailyMicros = () => parseDollars(daily());
  const runMicros = () => parseDollars(run());
  const dirty = () =>
    dailyMicros() !== (saved().dailyMicros ?? null) ||
    runMicros() !== (saved().runMicros ?? null);
  const problem = () => {
    if (dailyMicros() === undefined || runMicros() === undefined)
      return t('botSpend.capInvalid');
    return runMicros() === 0 ? t('botSpend.runCapZero') : undefined;
  };

  return (
    <SettingsSection
      title={t('botSpend.caps')}
      description={t('botSpend.capsDescription')}
    >
      <SaveForm
        label={t('botSpend.caps')}
        dirty={dirty()}
        problem={problem()}
        save={() =>
          props.source.saveCaps({
            dailyMicros: dailyMicros() ?? undefined,
            runMicros: runMicros() ?? undefined,
          })
        }
        onSaved={() => {
          setDaily(undefined);
          setRun(undefined);
        }}
      >
        {(saving) => (
          <div class="flex min-w-0 flex-wrap gap-4">
            <CapField
              label={t('botSpend.dailyCap')}
              hint={t('botSpend.dailyCapHint')}
              value={daily()}
              invalid={dailyMicros() === undefined}
              disabled={saving()}
              onInput={setDaily}
            />
            <CapField
              label={t('botSpend.runCap')}
              hint={t('botSpend.runCapHint', {
                amount: formatMicros(
                  props.limit.defaultRunCapMicros,
                  formatLocale()
                ),
              })}
              value={run()}
              invalid={runMicros() === undefined || runMicros() === 0}
              disabled={saving()}
              onInput={setRun}
            />
          </div>
        )}
      </SaveForm>
    </SettingsSection>
  );
}
