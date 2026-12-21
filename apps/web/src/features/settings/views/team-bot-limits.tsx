import {
  formatMicros,
  microsToInput,
  parseDollars,
} from '@app/features/usage/core/bot-limit';
import { formatLocale, t } from '@app/lib/i18n';
import { getDisplayName, tryRoxId } from '@core/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { queryReadyGate } from '@queries/gate';
import type { TeamBotLimits as Limits } from '@service-auth/generated/schemas/teamBotLimits';
import { Button } from '@ui';
import { createSignal, createUniqueId, For, Show } from 'solid-js';
import { SettingsCard, SettingsRow, SettingsSection } from '../primitives';
import {
  useSetTeamBotLimit,
  useTeamBotLimitsQuery,
} from '../queries/team-bot-limits';

/** One amount with its own Save. Empty takes the limit away. */
function LimitRow(props: {
  label: string;
  description: string;
  limitMicros: number | undefined;
  allowedMicros: number;
  save(limitMicros: number | null): Promise<unknown>;
}) {
  const id = createUniqueId();
  // Undefined follows what is saved, so a change made elsewhere shows.
  const [draft, setDraft] = createSignal<string>();
  const [saving, setSaving] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  const typed = () => draft() ?? microsToInput(props.limitMicros);
  const micros = () => parseDollars(typed());
  const dirty = () => micros() !== (props.limitMicros ?? null);

  const problem = () => {
    const amount = micros();
    if (amount === undefined) return t('teamBotLimits.invalid');
    if (amount !== null && amount > props.allowedMicros)
      return t('teamBotLimits.tooMuch', {
        amount: formatMicros(props.allowedMicros, formatLocale()),
      });
    return failed() ? t('teamBotLimits.saveFailed') : undefined;
  };

  const save = async () => {
    const amount = micros();
    if (!dirty() || amount === undefined || saving()) return;
    setSaving(true);
    setFailed(false);
    try {
      await props.save(amount);
      setDraft(undefined);
    } catch {
      setFailed(true);
    } finally {
      setSaving(false);
    }
  };

  return (
    <SettingsRow
      stackOnNarrow
      label={<span class="break-words">{props.label}</span>}
      description={props.description}
    >
      <form
        class="flex min-w-0 flex-col gap-1 @[460px]:items-end"
        onSubmit={(event) => {
          event.preventDefault();
          fireAndForget(save(), 'team-settings');
        }}
      >
        <div class="flex items-center gap-2">
          <input
            type="text"
            inputmode="decimal"
            autocomplete="off"
            class="settings-input w-28"
            aria-label={t('teamBotLimits.amountFor', { name: props.label })}
            aria-invalid={!!problem()}
            aria-describedby={problem() ? id : undefined}
            placeholder={t('teamBotLimits.notSet')}
            value={typed()}
            disabled={saving()}
            onInput={(event) => {
              setDraft(event.currentTarget.value);
              setFailed(false);
            }}
          />
          <Show when={dirty()}>
            <Button
              type="submit"
              size="sm"
              variant="primary"
              disabled={saving() || (!!problem() && !failed())}
            >
              {t('teamBotLimits.save')}
            </Button>
          </Show>
        </div>
        <Show when={problem()}>
          {(message) => (
            <p id={id} role="alert" class="text-xs text-failure-ink">
              {message()}
            </p>
          )}
        </Show>
      </form>
    </SettingsRow>
  );
}

function LimitRows(props: { limits: Limits; teamId: string }) {
  const change = useSetTeamBotLimit(() => props.teamId);
  const money = (micros: number) => formatMicros(micros, formatLocale());

  return (
    <SettingsCard>
      <LimitRow
        label={t('teamBotLimits.everyone')}
        description={t('teamBotLimits.everyoneDescription', {
          amount: money(props.limits.allowedMicros),
        })}
        limitMicros={props.limits.limitMicros}
        allowedMicros={props.limits.allowedMicros}
        save={(limitMicros) => change.mutateAsync({ limitMicros })}
      />
      <For each={props.limits.members}>
        {(member) => (
          <LimitRow
            label={getDisplayName(tryRoxId(member.userId))}
            description={t('teamBotLimits.memberDescription', {
              amount: money(
                Math.min(
                  props.limits.limitMicros ?? member.allowedMicros,
                  member.allowedMicros
                )
              ),
            })}
            limitMicros={member.limitMicros}
            allowedMicros={member.allowedMicros}
            save={(limitMicros) =>
              change.mutateAsync({ userId: member.userId, limitMicros })
            }
          />
        )}
      </For>
    </SettingsCard>
  );
}

/** Team › General › Bots: what people's personal bots may spend in a day, for
 *  the team's owner and admins. */
export function TeamBotLimits(props: { teamId: string }) {
  const limits = useTeamBotLimitsQuery(() => props.teamId);

  return (
    <SettingsSection
      title={t('teamBotLimits.title')}
      description={t('teamBotLimits.description')}
    >
      <Show
        when={queryReadyGate(limits) && limits.data}
        fallback={
          <Show
            when={limits.isError}
            fallback={
              <p class="text-sm text-ink-muted">{t('teamBotLimits.loading')}</p>
            }
          >
            <div class="flex items-center gap-2 text-sm text-ink-muted">
              {t('teamBotLimits.failed')}
              <Button
                size="sm"
                variant="secondary"
                onClick={() => fireAndForget(limits.refetch(), 'team-settings')}
              >
                {t('teamBotLimits.retry')}
              </Button>
            </div>
          </Show>
        }
      >
        {(data) => <LimitRows limits={data()} teamId={props.teamId} />}
      </Show>
    </SettingsSection>
  );
}
