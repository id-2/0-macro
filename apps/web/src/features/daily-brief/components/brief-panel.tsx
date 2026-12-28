import { formatLocale, t } from '@app/lib/i18n';
import WarningIcon from '@icon/system/regular/warning-circle.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, cn, Skeleton } from '@ui';
import { For, type JSX, Match, Show, Switch } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import type {
  Brief,
  BriefGroup,
  BriefItem,
  BriefSection,
  BriefSourceId,
} from '../core/brief';
import { BRIEF_SOURCE_META } from './brief-source-meta';
import { reasonText } from './reason-text';

const SKELETON_ROWS = ['w-3/5', 'w-4/5', 'w-1/2'];

const sourceNames = (sources: readonly BriefSourceId[]) =>
  new Intl.ListFormat(formatLocale(), { type: 'conjunction' }).format(
    sources.map((source) => t(BRIEF_SOURCE_META[source].title))
  );

function SourceIcon(props: { source: BriefSourceId; class?: string }) {
  return (
    <Dynamic
      component={BRIEF_SOURCE_META[props.source].icon}
      class={cn('size-4 shrink-0 text-ink-muted', props.class)}
      aria-hidden="true"
    />
  );
}

function BriefRow(props: { item: BriefItem; now: Date; showSource?: boolean }) {
  return (
    <li>
      <button
        type="button"
        onClick={() => props.item.open()}
        class="flex w-full items-start gap-3 rounded-lg px-2 py-1.5 text-left outline-none hover:bg-hover focus-visible:outline-2 focus-visible:outline-solid focus-visible:-outline-offset-2 focus-visible:outline-edge-focus touch:min-h-11"
      >
        <Show when={props.showSource}>
          <SourceIcon source={props.item.source} class="mt-0.5" />
        </Show>
        <span class="min-w-0 flex-1">
          <span class="line-clamp-2 text-sm text-ink wrap-break-word">
            {props.item.title || t('dailyBrief.untitled')}
          </span>
          <span
            class={cn(
              'block text-xs tabular-nums',
              props.item.reason.kind === 'overdue'
                ? 'text-failure'
                : 'text-ink-muted'
            )}
          >
            <Show when={props.item.from}>{(from) => <>{from()} · </>}</Show>
            {reasonText(props.item.reason, props.now)}
          </span>
        </span>
      </button>
    </li>
  );
}

function BriefGroupSection(props: {
  group: BriefGroup;
  now: Date;
  onOpenSource: (source: BriefSourceId) => void;
}) {
  const title = () => t(BRIEF_SOURCE_META[props.group.source].title);
  const more = () => {
    const { more: count, hasMore } = props.group;
    if (count === 0) return t('dailyBrief.openSection');
    return hasMore
      ? t('dailyBrief.moreThan', { count })
      : t('dailyBrief.more', { count });
  };
  return (
    <section
      aria-label={title()}
      data-testid={`brief-${props.group.source}`}
      class="min-w-0"
    >
      <header class="flex items-center gap-2 px-2">
        <SourceIcon source={props.group.source} />
        <h3 class="min-w-0 flex-1 text-sm font-medium text-ink">{title()}</h3>
        <Button
          variant="ghost"
          size="xs"
          aria-label={`${title()}. ${more()}`}
          onClick={() => props.onOpenSource(props.group.source)}
        >
          {more()}
        </Button>
      </header>
      <ul class="flex flex-col">
        <Key each={props.group.items} by="id">
          {(item) => <BriefRow item={item()} now={props.now} />}
        </Key>
      </ul>
    </section>
  );
}

/** Said before the rows: what is missing may be the most pressing. */
function BriefProblem(props: {
  role: 'alert' | 'status';
  testId: string;
  text: 'dailyBrief.sourcesFailed' | 'dailyBrief.stale';
  sections: readonly BriefSection[];
}) {
  return (
    <Show when={props.sections.length > 0}>
      <div
        role={props.role}
        data-testid={props.testId}
        class="flex flex-wrap items-center gap-2 px-2"
      >
        <WarningIcon class="size-4 shrink-0 text-failure" aria-hidden="true" />
        <span class="text-sm text-ink">
          {t(props.text, {
            sources: sourceNames(props.sections.map(({ source }) => source)),
          })}
        </span>
        <Button
          variant="secondary"
          size="xs"
          onClick={() => {
            for (const section of props.sections) section.retry();
          }}
        >
          {t('dailyBrief.retry')}
        </Button>
      </div>
    </Show>
  );
}

/** What the brief leaves out and why, said apart from what is empty. */
function BriefGaps(props: {
  brief: Brief;
  onConnect: (source: BriefSourceId) => void;
}) {
  return (
    <div class="flex flex-col gap-2 px-2 empty:hidden">
      <Show when={props.brief.noAccess.length > 0}>
        <p class="text-sm text-ink-muted" data-testid="brief-no-access">
          {t('dailyBrief.noAccess', {
            sources: sourceNames(props.brief.noAccess),
          })}
        </p>
      </Show>
      <For each={props.brief.notConnected}>
        {(source) => (
          <div
            data-testid={`brief-connect-${source}`}
            class="flex flex-wrap items-center gap-2"
          >
            <span class="text-sm text-ink-muted">
              {t('dailyBrief.notConnected', {
                source: t(BRIEF_SOURCE_META[source].title),
              })}
            </span>
            <Button
              variant="secondary"
              size="xs"
              onClick={() => props.onConnect(source)}
            >
              {t('dailyBrief.connect')}
            </Button>
          </div>
        )}
      </For>
    </div>
  );
}

export function BriefLoading() {
  return (
    <Skeleton.Root
      label={t('dailyBrief.loading')}
      class="flex flex-col gap-3 px-2 py-2"
    >
      <For each={SKELETON_ROWS}>
        {(width) => <Skeleton.Box class={`h-4 ${width}`} />}
      </For>
    </Skeleton.Root>
  );
}

function Notice(props: { children: JSX.Element }) {
  return <p class="px-2 py-4 text-sm text-ink-muted">{props.children}</p>;
}

/**
 * The day's brief: what waits for the person first, then the news of each
 * source, then what could not be read.
 */
export function BriefPanel(props: {
  brief: Brief;
  now: Date;
  /** No source is chosen in the settings. */
  nothingChosen: boolean;
  onOpenSource: (source: BriefSourceId) => void;
  onConnect: (source: BriefSourceId) => void;
}) {
  const nothingListed = () =>
    props.brief.actions.length === 0 && props.brief.groups.length === 0;
  const summary = () => {
    if (props.brief.actionCount > 0) {
      return t('dailyBrief.summary', { count: props.brief.actionCount });
    }
    return props.brief.loading
      ? t('dailyBrief.loading')
      : t('dailyBrief.summaryNone');
  };
  // Silence is good news only when every source answered.
  const canSummarize = () => {
    const { actionCount, loading, complete, quiet } = props.brief;
    if (actionCount > 0) return true;
    return (loading || complete) && (quiet.length > 0 || !nothingListed());
  };
  const isEmpty = () =>
    nothingListed() && props.brief.complete && props.brief.quiet.length > 0;

  return (
    <Show
      when={!props.nothingChosen}
      fallback={<Notice>{t('dailyBrief.nothingChosen')}</Notice>}
    >
      <div class="flex flex-col gap-5" aria-busy={props.brief.loading}>
        <Show when={canSummarize()}>
          <p class="px-2 text-sm text-ink-muted" data-testid="brief-summary">
            {summary()}
          </p>
        </Show>

        <BriefProblem
          role="alert"
          testId="brief-failed"
          text="dailyBrief.sourcesFailed"
          sections={props.brief.failed}
        />
        <BriefProblem
          role="status"
          testId="brief-outdated"
          text="dailyBrief.stale"
          sections={props.brief.outdated}
        />

        <Show when={props.brief.actions.length > 0}>
          <section
            aria-label={t('dailyBrief.actions')}
            data-testid="brief-actions"
          >
            <h3 class="px-2 pb-1 text-sm font-medium text-ink">
              {t('dailyBrief.actions')}
            </h3>
            <ul class="flex flex-col">
              <Key each={props.brief.actions} by="id">
                {(item) => (
                  <BriefRow item={item()} now={props.now} showSource />
                )}
              </Key>
            </ul>
          </section>
        </Show>

        <div class="grid grid-cols-1 gap-x-6 gap-y-5 empty:hidden @2xl/brief:grid-cols-2">
          <Key each={props.brief.groups} by="source">
            {(group) => (
              <BriefGroupSection
                group={group()}
                now={props.now}
                onOpenSource={props.onOpenSource}
              />
            )}
          </Key>
        </div>

        <Switch>
          <Match when={props.brief.loading}>
            <BriefLoading />
          </Match>
          <Match when={isEmpty()}>
            <div data-testid="brief-empty">
              <Notice>{t('dailyBrief.empty')}</Notice>
            </div>
          </Match>
          <Match when={props.brief.quiet.length > 0}>
            <p
              class="px-2 text-xs text-ink-muted"
              data-testid="brief-quiet-sources"
            >
              {t('dailyBrief.quiet', {
                sources: sourceNames(props.brief.quiet),
              })}
            </p>
          </Match>
        </Switch>

        <BriefGaps brief={props.brief} onConnect={props.onConnect} />
      </div>
    </Show>
  );
}
