import { t } from '@app/lib/i18n';
import type { ConnectedModel } from '@service-auth/generated/schemas/connectedModel';
import { Button, Skeleton } from '@ui';
import { Match, Show, Switch } from 'solid-js';
import type { MemberStats } from '../core/team-member-activity';
import { usageCountedSince } from '../core/team-usage';
import { UsageFigures, UsagePeriod } from './usage-figures';

const MODEL_NAMES: Record<ConnectedModel, string> = {
  claude: 'Claude',
  codex: 'Codex',
  cursor: 'Cursor',
};

/** What opens under a member's row: a way to write to them and what they used. */
export function TeamMemberDetails(props: {
  stats: MemberStats;
  /** Left out on the viewer's own row. */
  onMessage?: () => void;
}) {
  const ready = () =>
    props.stats.status === 'ready' ? props.stats : undefined;
  const failed = () =>
    props.stats.status === 'error' ? props.stats : undefined;

  return (
    <div class="flex flex-col items-start gap-3">
      <Switch>
        <Match when={props.stats.status === 'loading'}>
          <Skeleton.Root label={t('teamMembers.statsLoading')} class="w-full">
            <Skeleton.Box class="h-10 w-full" />
          </Skeleton.Root>
        </Match>
        <Match when={props.stats.status === 'private'}>
          <p class="text-xs text-ink-muted">{t('teamMembers.statsPrivate')}</p>
        </Match>
        <Match when={failed()}>
          {(error) => (
            <div role="alert" class="flex flex-wrap items-center gap-2">
              <span class="text-xs text-ink">
                {t('teamMembers.statsFailed')}
              </span>
              <Button variant="ghost" size="sm" onClick={() => error().retry()}>
                {t('teamMembers.retry')}
              </Button>
            </div>
          )}
        </Match>
        <Match when={ready()}>
          {(stats) => (
            <div class="flex w-full flex-col gap-3">
              <UsageFigures
                figures={stats().usage}
                models={
                  stats()
                    .usage.connectedModels.map((model) => MODEL_NAMES[model])
                    .join(', ') || t('teamMembers.modelsNone')
                }
              />
              <UsagePeriod
                since={usageCountedSince(stats().since, stats().usage)}
              />
            </div>
          )}
        </Match>
      </Switch>
      <Show when={props.onMessage}>
        {(onMessage) => (
          <Button variant="secondary" size="sm" onClick={() => onMessage()()}>
            {t('teamMembers.message')}
          </Button>
        )}
      </Show>
    </div>
  );
}
