import { formatLocale, t } from '@app/lib/i18n';
import ChevronDownIcon from '@icon/system/regular/caret-down.svg';
import type { MemberConsumption } from '@service-auth/generated/schemas/memberConsumption';
import type { TeamConsumption } from '@service-auth/generated/schemas/teamConsumption';
import { Button, cn, DatePicker, Skeleton, Tabs } from '@ui';
import {
  createSignal,
  createUniqueId,
  For,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { match } from 'ts-pattern';
import {
  type ConsumptionPeriod,
  isPeriodTooLong,
  MAX_PERIOD_DAYS,
  memberCoverage,
  movePeriodEnd,
  type PeriodChoice,
  recordsStartLate,
} from '../core/team-consumption';
import { totalDisk } from '../core/team-usage';
import { SettingsCard, SettingsSection } from '../primitives';
import { ConsumptionBreakdown, costText } from './consumption-breakdown';

const moment = (iso: string) =>
  new Intl.DateTimeFormat(formatLocale(), {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(iso));

/** What is known of a period's report. */
export type ConsumptionReport =
  | { status: 'loading' }
  | { status: 'error' }
  /** The server gave up adding the period up. */
  | { status: 'tooSlow' }
  | { status: 'ready'; report: TeamConsumption };

export type MemberIdentity = { name: string; email?: string };

function PeriodFields(props: {
  period: ConsumptionPeriod;
  today: string;
  onChange: (period: ConsumptionPeriod) => void;
}) {
  const set = (end: keyof ConsumptionPeriod) => (day: string) => {
    if (day) props.onChange(movePeriodEnd(props.period, end, day));
  };
  return (
    <div class="flex flex-wrap items-center gap-2">
      <DatePicker
        aria-label={t('teamConsumption.from')}
        size="sm"
        required
        value={props.period.from}
        max={props.today}
        onChange={set('from')}
      />
      <span aria-hidden="true" class="text-ink-muted">
        –
      </span>
      <DatePicker
        aria-label={t('teamConsumption.to')}
        size="sm"
        required
        value={props.period.to}
        max={props.today}
        onChange={set('to')}
      />
    </div>
  );
}

function MemberRow(props: {
  member: MemberConsumption;
  report: TeamConsumption;
  identity: MemberIdentity;
}) {
  const [open, setOpen] = createSignal(false);
  const detailsId = createUniqueId();
  const former = () => props.member.seat === 'former';
  const coverage = () =>
    match(memberCoverage(props.member, props.report))
      .with({ kind: 'whole' }, () => undefined)
      .with({ kind: 'since' }, ({ at }) =>
        t('teamConsumption.countedSince', { when: moment(at) })
      )
      .with({ kind: 'unrecorded' }, () => t('teamConsumption.joinUnrecorded'))
      .exhaustive();
  const notes = () =>
    [
      props.member.agent && t('teamConsumption.agentMember'),
      former() && t('teamConsumption.formerMember'),
      coverage(),
    ].filter(Boolean);
  return (
    <div data-consumption-member={props.member.userId}>
      <div class="flex items-center gap-3 px-4 py-3">
        <div class="min-w-0 flex-1">
          <div class="text-sm font-medium text-ink wrap-anywhere">
            {props.identity.name}
          </div>
          <Show when={props.identity.email}>
            <div class="text-xs text-ink-muted wrap-anywhere">
              {props.identity.email}
            </div>
          </Show>
          <For each={notes()}>
            {(note) => <div class="text-xs text-ink-muted">{note}</div>}
          </For>
        </div>
        <div class="shrink-0 text-right text-sm tabular-nums text-ink">
          <Show when={coverage() !== t('teamConsumption.joinUnrecorded')}>
            {costText(props.member.used.total)}
          </Show>
        </div>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={t('teamConsumption.details', {
            name: props.identity.name,
          })}
          aria-expanded={open()}
          aria-controls={open() ? detailsId : undefined}
          onClick={() => setOpen(!open())}
        >
          <ChevronDownIcon
            class={cn(
              'size-4 transition-transform motion-reduce:transition-none',
              !open() && 'rotate-180'
            )}
          />
        </Button>
      </div>
      <Show when={open()}>
        <div id={detailsId} class="px-4 pb-4">
          <ConsumptionBreakdown
            used={props.member.used}
            disk={former() ? 'former' : props.member.disk}
          />
        </div>
      </Show>
    </div>
  );
}

function Report(props: {
  report: TeamConsumption;
  identityOf: (userId: string) => MemberIdentity;
}) {
  const lateRecords = () => recordsStartLate(props.report);
  return (
    <>
      <Show when={lateRecords()}>
        {(since) => (
          <p class="text-sm text-ink">
            {t('teamConsumption.recordsSince', { when: moment(since()) })}
          </p>
        )}
      </Show>
      <SettingsCard>
        <div class="flex flex-col gap-3 px-4 py-4">
          <h3 class="text-sm font-medium text-ink">
            {t('teamConsumption.wholeTeam')}
          </h3>
          <ConsumptionBreakdown
            used={props.report.team}
            disk={totalDisk(props.report.members.map(({ disk }) => disk))}
          />
        </div>
      </SettingsCard>
      <h3 class="text-sm font-medium text-ink">
        {t('teamConsumption.people')}
      </h3>
      <SettingsCard class="max-h-[640px] overflow-y-auto! overscroll-contain">
        <For each={props.report.members}>
          {(member) => (
            <MemberRow
              member={member}
              report={props.report}
              identity={props.identityOf(member.userId)}
            />
          )}
        </For>
      </SettingsCard>
    </>
  );
}

/**
 * What each person on the team consumed over a period, by day and by
 * resource, for the team's owner.
 */
export function TeamConsumptionSection(props: {
  choice: PeriodChoice;
  onChoice: (choice: PeriodChoice) => void;
  period: ConsumptionPeriod;
  onPeriod: (period: ConsumptionPeriod) => void;
  /** The last day that can be chosen. */
  today: string;
  state: ConsumptionReport;
  refreshing: boolean;
  /** The report on screen is older: reading it again failed. */
  refreshFailed: boolean;
  onRefresh: () => void;
  identityOf: (userId: string) => MemberIdentity;
}) {
  const ready = () =>
    props.state.status === 'ready' ? props.state.report : undefined;
  const failure = () =>
    match(props.state)
      .with({ status: 'error' }, () => t('teamConsumption.failed'))
      .with({ status: 'tooSlow' }, () => t('teamConsumption.tooSlow'))
      .otherwise(() => undefined);
  return (
    <SettingsSection
      title={t('teamConsumption.title')}
      description={t('teamConsumption.description')}
    >
      <div class="flex flex-col gap-3">
        <div class="flex flex-wrap items-center gap-2">
          <Tabs
            aria-label={t('teamConsumption.period')}
            size="sm"
            wrap
            value={props.choice}
            onChange={props.onChoice}
            options={[
              { value: 'thisMonth', label: t('teamConsumption.thisMonth') },
              { value: 'lastMonth', label: t('teamConsumption.lastMonth') },
              { value: 'custom', label: t('teamConsumption.custom') },
            ]}
          />
          <Show when={props.choice === 'custom'}>
            <PeriodFields
              period={props.period}
              today={props.today}
              onChange={props.onPeriod}
            />
          </Show>
        </div>
        <Switch
          fallback={
            <Skeleton.Root label={t('teamConsumption.loading')}>
              <Skeleton.Box class="h-40 w-full" />
            </Skeleton.Root>
          }
        >
          <Match when={isPeriodTooLong(props.period)}>
            <p role="alert" class="text-sm text-ink">
              {t('teamConsumption.tooLong', { days: MAX_PERIOD_DAYS })}
            </p>
          </Match>
          <Match when={failure()}>
            {(message) => (
              <div role="alert" class="flex flex-wrap items-center gap-2">
                <span class="text-sm text-ink">{message()}</span>
                <Button variant="ghost" size="sm" onClick={props.onRefresh}>
                  {t('teamConsumption.retry')}
                </Button>
              </div>
            )}
          </Match>
          <Match when={ready()}>
            {(report) => (
              <>
                <Report report={report()} identityOf={props.identityOf} />
                <div class="flex flex-wrap items-center gap-2 text-xs text-ink-muted">
                  <span role="status">
                    {t('teamConsumption.readAt', {
                      when: moment(report().readAt),
                    })}
                  </span>
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={props.refreshing}
                    onClick={props.onRefresh}
                  >
                    {t('teamConsumption.refresh')}
                  </Button>
                </div>
                <Show when={props.refreshFailed}>
                  <p role="alert" class="text-xs text-ink">
                    {t('teamConsumption.refreshFailed')}
                  </p>
                </Show>
                <p class="text-xs text-ink-muted">
                  {t('teamConsumption.utcDays')} {t('teamConsumption.costNote')}{' '}
                  {t('teamConsumption.notRecorded')}
                </p>
              </>
            )}
          </Match>
        </Switch>
      </div>
    </SettingsSection>
  );
}
