import { formatLocale, t } from '@app/lib/i18n';
import { formatStorageBytes } from '@queries/auth/user-quota';
import { type JSX, Show } from 'solid-js';
import type { UsageFigures as Figures } from '../core/team-usage';

export const compactNumber = (value: number) =>
  new Intl.NumberFormat(formatLocale(), {
    notation: 'compact',
    maximumFractionDigits: 1,
  }).format(value);
const whole = (value: number) =>
  new Intl.NumberFormat(formatLocale()).format(value);

export function UsageFigure(props: {
  label: string;
  value: string;
  detail?: string;
}) {
  return (
    <div class="min-w-0">
      <dt class="text-xs text-ink-muted">{props.label}</dt>
      <dd>
        <div class="text-sm tabular-nums text-ink wrap-break-word">
          {props.value}
        </div>
        <Show when={props.detail}>
          <div class="text-xs text-ink-muted">{props.detail}</div>
        </Show>
      </dd>
    </div>
  );
}

export function diskText(disk: Figures['disk']) {
  if (!disk) return t('teamMembers.diskNone');
  const amounts = {
    used: formatStorageBytes(disk.usedBytes, disk.quotaBytes),
    quota: formatStorageBytes(disk.quotaBytes),
  };
  return disk.complete
    ? t('teamMembers.diskOf', amounts)
    : t('teamMembers.diskAtLeast', amounts);
}

/** Tokens, sessions, runs, disk and own models, for a person or a team. */
export function UsageFigures(props: {
  figures: Figures;
  models: string;
  /** Figures that come before these. */
  children?: JSX.Element;
}) {
  return (
    <dl class="grid grid-cols-[repeat(auto-fit,minmax(9.5rem,1fr))] gap-x-4 gap-y-3">
      {props.children}
      <UsageFigure
        label={t('teamMembers.tokens')}
        value={compactNumber(
          props.figures.inputTokens + props.figures.outputTokens
        )}
        detail={t('teamMembers.tokensDetail', {
          input: compactNumber(props.figures.inputTokens),
          output: compactNumber(props.figures.outputTokens),
          cached: compactNumber(props.figures.cachedTokens),
        })}
      />
      <UsageFigure
        label={t('teamMembers.agentSessions')}
        value={whole(props.figures.agentSessions)}
      />
      <UsageFigure
        label={t('teamMembers.routineRuns')}
        value={whole(props.figures.routineRuns)}
      />
      <UsageFigure
        label={t('teamMembers.disk')}
        value={diskText(props.figures.disk)}
      />
      <UsageFigure label={t('teamMembers.models')} value={props.models} />
    </dl>
  );
}

const dayMonth = (iso: string) =>
  new Intl.DateTimeFormat(formatLocale(), {
    day: 'numeric',
    month: 'long',
  }).format(new Date(iso));

/** Without `since` it isn't recorded when the person joined the team. */
export function UsagePeriod(props: { since: string | undefined }) {
  return (
    <p class="text-xs text-ink-muted">
      {props.since
        ? t('teamMembers.statsPeriod', { since: dayMonth(props.since) })
        : t('teamMembers.statsUncounted')}
    </p>
  );
}

export const formatUsageDay = dayMonth;
