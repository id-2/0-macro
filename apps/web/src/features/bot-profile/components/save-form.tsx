import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, type JSX, Show } from 'solid-js';
import type { Outcome } from '../context/bot-profile-context';
import { createChange } from '../primitives/lifecycle';

/** A part of the settings with its own Save button and its own errors. */
export function SaveForm(props: {
  /** Names the form for a screen reader. */
  label: string;
  dirty: boolean;
  /** Why it can't be saved as it is, when something is missing. */
  problem?: string;
  save(): Promise<Outcome>;
  onSaved(): void;
  failure?(outcome: Extract<Outcome, { ok: false }>): string;
  children: (saving: () => boolean) => JSX.Element;
}) {
  const change = createChange();
  const [error, setError] = createSignal<string>();

  const submit = async () => {
    if (!props.dirty || props.problem) return;
    setError(undefined);
    const outcome = await change.run(() => props.save());
    if (!outcome) return;
    if (outcome.ok) props.onSaved();
    else setError(props.failure?.(outcome) ?? t('botProfile.saveFailed'));
  };

  return (
    <form
      aria-label={props.label}
      class="grid min-w-0 grid-cols-1 gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        fireAndForget(submit(), 'bot-profile');
      }}
    >
      {props.children(change.pending)}
      <Show when={error() ?? (props.dirty ? props.problem : undefined)}>
        {(message) => (
          <p role="alert" class="text-sm text-failure">
            {message()}
          </p>
        )}
      </Show>
      <div class="flex">
        <Button
          type="submit"
          size="sm"
          variant="primary"
          disabled={!props.dirty || !!props.problem || change.pending()}
        >
          {change.pending() ? t('botProfile.saving') : t('botProfile.save')}
        </Button>
      </div>
    </form>
  );
}
