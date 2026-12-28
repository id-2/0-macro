import { compactAge } from '@app/features/agents-view/core/format-age';
import { formatLocale, t } from '@app/lib/i18n';
import type { MailWidgetSettings } from '@service-auth/generated/schemas';
import { Key } from '@solid-primitives/keyed';
import { Button, Skeleton } from '@ui';
import { parseISO } from 'date-fns';
import {
  type Accessor,
  createUniqueId,
  For,
  type JSX,
  Match,
  Show,
  Switch,
} from 'solid-js';
import { match } from 'ts-pattern';
import type {
  MailBrief,
  MailConnection,
  MailRow,
} from '../../core/mail-widget';
import type { DraftState } from '../../queries/mail-drafts';
import {
  HomeListError,
  type HomeWidgetAction,
  HomeWidgetFrame,
  HomeWidgetNotice,
} from '../HomeWidgetFrame';
import type { HomeListStatus } from '../types';

export type MailList = {
  status: HomeListStatus;
  rows: readonly MailRow[];
  /** How many there are, when more than the rows. */
  total?: number;
  stale?: boolean;
  retry?: () => void;
};

export type MailAssistantWidgetProps = {
  connection: MailConnection;
  settings: MailWidgetSettings;
  incoming: MailList;
  /**
   * Mail sorted by what it needs. `undefined` when the account has no such
   * sorting: then nothing is known about who waits for a reply.
   */
  focus: (MailList & { brief: MailBrief }) | undefined;
  checkedAt?: Date;
  controls?: JSX.Element;
  onOpen: (id: string) => void;
  onOpenMail: () => void;
  onConnect: () => void;
  onRetry: () => void;
  /** The draft button of a letter. It lives as long as the letter is listed. */
  renderDraft: (row: Accessor<MailRow>) => JSX.Element;
};

function MailSection(props: {
  title: string;
  meta?: string;
  children: JSX.Element;
}) {
  const id = createUniqueId();
  return (
    <section aria-labelledby={id} class="min-w-0 py-1.5">
      <div class="flex flex-wrap items-baseline gap-x-2 px-2 pb-1">
        <h3 id={id} class="text-xs font-medium text-ink-muted">
          {props.title}
        </h3>
        <Show when={props.meta}>
          <span class="text-xs tabular-nums text-ink-extra-muted">
            {props.meta}
          </span>
        </Show>
      </div>
      {props.children}
    </section>
  );
}

function LoadingRows(props: { rows: number }) {
  return (
    <Skeleton.Root
      label={t('home.loading')}
      class="flex flex-col gap-3 px-2 py-2"
    >
      <For each={Array.from({ length: Math.min(props.rows, 3) })}>
        {() => <Skeleton.Box class="h-4 w-4/5" />}
      </For>
    </Skeleton.Root>
  );
}

const dueLabel = (day: string) =>
  t('homeWidgets.dueOn', {
    date: new Intl.DateTimeFormat(formatLocale(), {
      day: 'numeric',
      month: 'short',
    }).format(parseISO(day)),
  });

function LetterRow(props: {
  row: MailRow;
  onOpen: () => void;
  draft?: JSX.Element;
}) {
  return (
    <li class="flex flex-wrap items-center gap-x-1">
      <button
        type="button"
        onClick={() => props.onOpen()}
        class="flex min-h-8 min-w-0 flex-1 basis-56 items-center gap-2 rounded-lg px-2 py-1 text-left outline-none hover:bg-hover focus-visible:outline-2 focus-visible:outline-solid focus-visible:-outline-offset-2 focus-visible:outline-edge-focus touch:min-h-11"
      >
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="flex min-w-0 items-center gap-1.5">
            <Show when={props.row.unread}>
              <span
                role="img"
                aria-label={t('homeWidgets.unread')}
                class="size-1.5 shrink-0 rounded-full bg-accent"
              />
            </Show>
            <span class="truncate text-sm text-ink">
              {props.row.subject || t('home.untitled')}
            </span>
          </span>
          <span class="truncate text-xs text-ink-muted">
            {props.row.sender}
          </span>
        </span>
        <Show when={props.row.dueOn}>
          {(day) => (
            <span class="shrink-0 rounded-md bg-hover px-1.5 py-0.5 text-xs text-ink-muted">
              {dueLabel(day())}
            </span>
          )}
        </Show>
        <Show when={props.row.time}>
          {(time) => (
            <span class="shrink-0 text-xs tabular-nums text-ink-muted">
              {compactAge(time(), Date.now(), formatLocale())}
            </span>
          )}
        </Show>
      </button>
      {props.draft}
    </li>
  );
}

function LetterList(props: {
  list: MailList;
  expected: number;
  empty: string;
  onOpen: (id: string) => void;
  offersDraft: (id: string) => boolean;
  renderDraft: (row: Accessor<MailRow>) => JSX.Element;
}) {
  return (
    <Switch>
      <Match when={props.list.status === 'loading'}>
        <LoadingRows rows={props.expected} />
      </Match>
      <Match when={props.list.status === 'error'}>
        <HomeListError retry={props.list.retry} />
      </Match>
      <Match when={props.list.rows.length === 0}>
        <p class="px-2 py-1 text-sm text-ink-muted">{props.empty}</p>
      </Match>
      <Match when={true}>
        <Show when={props.list.stale}>
          <p role="status" class="px-2 pb-1 text-xs text-ink-muted">
            {t('home.refreshFailed')}
          </p>
        </Show>
        <ul class="flex flex-col">
          {/* A refresh keeps the row, and with it the focus on its buttons. */}
          <Key each={props.list.rows} by="id">
            {(row) => (
              <LetterRow
                row={row()}
                onOpen={() => props.onOpen(row().id)}
                draft={
                  <Show when={props.offersDraft(row().id)}>
                    {props.renderDraft(row)}
                  </Show>
                }
              />
            )}
          </Key>
        </ul>
      </Match>
    </Switch>
  );
}

function BriefLines(props: { brief: MailBrief }) {
  const lines = () => [
    t('homeWidgets.briefNeedsReply', { count: props.brief.needsReply }),
    t('homeWidgets.briefAwaiting', { count: props.brief.awaiting }),
    t('homeWidgets.briefDue', { count: props.brief.due }),
  ];
  return (
    <ul class="flex flex-col gap-0.5 px-2">
      <For each={lines()}>
        {(line) => <li class="text-sm text-ink">{line}</li>}
      </For>
    </ul>
  );
}

function MailSections(props: MailAssistantWidgetProps) {
  const settings = () => props.settings;
  const usesFocus = () => settings().needsReply || settings().brief;
  const listedToAnswer = (id: string) =>
    Boolean(settings().needsReply) &&
    (props.focus?.rows.some((row) => row.id === id) ?? false);
  return (
    <Show
      when={settings().incoming || usesFocus()}
      fallback={<HomeWidgetNotice text={t('homeWidgets.nothingChosen')} />}
    >
      <div class="flex flex-col divide-y divide-edge-divider">
        <Show when={usesFocus() && !props.focus}>
          <p class="px-2 py-1.5 text-sm text-ink-muted">
            {t('homeWidgets.focusOff')}
          </p>
        </Show>
        <Show when={settings().brief && props.focus}>
          {(focus) => (
            <MailSection
              title={t('homeWidgets.brief')}
              meta={t('homeWidgets.briefWindow')}
            >
              <Switch>
                <Match when={focus().status === 'ready'}>
                  <BriefLines brief={focus().brief} />
                </Match>
                <Match when={focus().status === 'loading'}>
                  <LoadingRows rows={3} />
                </Match>
                <Match when={focus().status === 'error'}>
                  <HomeListError retry={focus().retry} />
                </Match>
              </Switch>
            </MailSection>
          )}
        </Show>
        <Show when={settings().needsReply && props.focus}>
          {(focus) => (
            <MailSection
              title={t('homeWidgets.needsReply')}
              meta={
                (focus().total ?? 0) > focus().rows.length
                  ? t('homeWidgets.needsReplyMore', {
                      shown: focus().rows.length,
                      total: focus().total ?? 0,
                    })
                  : undefined
              }
            >
              <LetterList
                list={focus()}
                expected={settings().rows ?? 3}
                empty={t('homeWidgets.needsReplyEmpty')}
                onOpen={props.onOpen}
                offersDraft={() => settings().drafts ?? true}
                renderDraft={props.renderDraft}
              />
            </MailSection>
          )}
        </Show>
        <Show when={settings().incoming}>
          <MailSection title={t('homeWidgets.incoming')}>
            <LetterList
              list={props.incoming}
              expected={settings().rows ?? 3}
              empty={t('homeWidgets.incomingEmpty')}
              onOpen={props.onOpen}
              // One letter has one draft button, beside the reason to answer.
              offersDraft={(id) =>
                (settings().drafts ?? true) && !listedToAnswer(id)
              }
              renderDraft={props.renderDraft}
            />
          </MailSection>
        </Show>
      </div>
    </Show>
  );
}

/**
 * The person's mail on Home: what came, what waits for a reply, and a button
 * that prepares a draft. Nothing here sends a letter.
 */
export function MailAssistantWidget(props: MailAssistantWidgetProps) {
  const actions = (): HomeWidgetAction[] => [
    { label: t('home.open'), onClick: props.onOpenMail },
  ];
  return (
    <HomeWidgetFrame
      id="mail-assistant"
      checkedAt={props.checkedAt}
      actions={actions()}
      controls={props.controls}
    >
      {/* Only a change of connection changes what is on screen. */}
      <Show when={props.connection} keyed>
        {(connection) =>
          match(connection)
            .with('loading', () => <LoadingRows rows={3} />)
            .with('error', () => <HomeListError retry={props.onRetry} />)
            .with('no_access', () => (
              <HomeWidgetNotice text={t('homeWidgets.noMailAccess')} />
            ))
            .with('not_connected', () => (
              <HomeWidgetNotice
                text={t('homeWidgets.notConnected')}
                action={{
                  label: t('homeWidgets.connectMail'),
                  onClick: props.onConnect,
                }}
              />
            ))
            .with('expired', () => (
              <HomeWidgetNotice
                text={t('homeWidgets.expired')}
                action={{
                  label: t('homeWidgets.reconnectMail'),
                  onClick: props.onConnect,
                }}
              />
            ))
            .with('connected', () => <MailSections {...props} />)
            .exhaustive()
        }
      </Show>
    </HomeWidgetFrame>
  );
}

/** The button that prepares a reply draft, and then what came of it. */
export function MailDraftButton(props: {
  subject: string;
  state: DraftState;
  offline: boolean;
  onPrepare: () => void;
  onOpen: () => void;
}) {
  const outcome = () =>
    match(props.state)
      .with('idle', 'writing', () => undefined)
      .with('created', () => t('homeWidgets.draftReady'))
      .with('existing', () => t('homeWidgets.draftExists'))
      .with('skipped', () => t('homeWidgets.draftSkipped'))
      .with('failed', () => t('homeWidgets.draftFailed'))
      .exhaustive();
  const canPrepare = () => props.state === 'idle' || props.state === 'failed';
  const hasDraft = () =>
    props.state === 'created' || props.state === 'existing';
  return (
    <div class="flex flex-wrap items-center gap-x-2 gap-y-1 px-2 pb-1 touch:pb-2">
      <span role="status" class="text-xs text-ink-muted empty:hidden">
        {props.state === 'writing'
          ? t('homeWidgets.draftWriting')
          : outcome()}
      </span>
      <Show when={canPrepare() && props.offline}>
        <span class="text-xs text-ink-muted">
          {t('homeWidgets.draftOffline')}
        </span>
      </Show>
      <Show when={canPrepare() && !props.offline}>
        <Button
          variant="secondary"
          size="xs"
          aria-label={t('homeWidgets.draftNamed', { subject: props.subject })}
          onClick={() => props.onPrepare()}
        >
          {props.state === 'failed' ? t('home.retry') : t('homeWidgets.draft')}
        </Button>
      </Show>
      <Show when={hasDraft()}>
        <Button variant="secondary" size="xs" onClick={() => props.onOpen()}>
          {t('homeWidgets.draftOpen')}
        </Button>
      </Show>
    </div>
  );
}
