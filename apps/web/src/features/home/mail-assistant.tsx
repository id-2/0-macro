import { useEmailTabAvailability } from '@app/features/email-view/tab-availability';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { enableEmailDraftReply } from '@core/constant/featureFlags';
import { useSettingsState } from '@core/constant/SettingsState';
import { createBrowserOfflineSignal } from '@core/util/connectivity';
import { fireAndForget } from '@core/util/fireAndForget';
import { type EntityData, isEmailEntity } from '@entity';
import { useEmailFocusQuery } from '@queries/email/focus';
import { useEmailLinksQuery } from '@queries/email/link';
import { queryReadyGate } from '@queries/gate';
import type { HomeWidgetState } from '@service-auth/generated/schemas';
import { format } from 'date-fns';
import { createMemo, Show } from 'solid-js';
import { match } from 'ts-pattern';
import type { HomeListStatus } from './bento/types';
import {
  MailAssistantWidget,
  MailDraftButton,
  type MailList,
} from './bento/widgets/MailAssistantWidget';
import { useHomeSurface, useWidgetState } from './context/home-surface-context';
import {
  isIncoming,
  lettersToAnswer,
  type MailConnection,
  type MailRow,
  mailBrief,
  mailConnection,
  mailRow,
} from './core/mail-widget';
import { useHomeNavigation } from './home-navigation';
import { HOME_INCOMING_MAIL_INPUT } from './queries/home-widget-inputs';
import { usePrepareDraft } from './queries/mail-drafts';
import { isRefused } from './queries/session-outcomes';
import { useHomeEntities } from './queries/use-home-lists';
import { useWidgetSetup, WidgetSetupButton } from './widget-setup';

const ID = 'mail-assistant';

const isIncomingLetter = (entity: EntityData) =>
  isEmailEntity(entity) && isIncoming(entity);

function DraftAction(props: { row: MailRow; onOpen: () => void }) {
  const surface = useHomeSurface();
  const flag = useFeatureFlag(enableEmailDraftReply);
  const offline = createBrowserOfflineSignal();
  const draft = usePrepareDraft(() => props.row.id);
  return (
    <Show when={flag().enabled && props.row.own}>
      <MailDraftButton
        subject={props.row.subject}
        state={draft.state()}
        offline={offline()}
        onPrepare={() => {
          surface.count(ID, 'prepare_draft');
          draft.prepare();
        }}
        onOpen={props.onOpen}
      />
    </Show>
  );
}

export function ConnectedMailAssistantWidget() {
  const navigation = useHomeNavigation();
  const surface = useHomeSurface();
  const { openSettings } = useSettingsState();
  const setup = useWidgetSetup();
  const settings = () => setup.settings()?.mail;
  const inboxes = useEmailLinksQuery();
  const drafting = useFeatureFlag(enableEmailDraftReply);

  const ownInboxes = createMemo(() =>
    queryReadyGate(inboxes)
      ? inboxes.data.links.filter((link) => link.is_own).map(({ id }) => id)
      : []
  );
  const connection = createMemo((): MailConnection => {
    if (!settings()) return 'loading';
    if (inboxes.isError && isRefused(inboxes.error)) return 'no_access';
    if (queryReadyGate(inboxes)) return mailConnection(inboxes.data.links);
    return inboxes.isError ? 'error' : 'loading';
  });
  const connected = () => connection() === 'connected';
  const rowLimit = () => settings()?.rows;

  const incoming = useHomeEntities(
    () =>
      connected() && settings()?.incoming
        ? HOME_INCOMING_MAIL_INPUT
        : undefined,
    () => isIncomingLetter
  );
  const incomingRows = createMemo(() =>
    incoming
      .entities()
      .filter(isEmailEntity)
      .slice(0, rowLimit())
      .map((letter) => mailRow(letter, ownInboxes()))
  );

  const tabs = useEmailTabAvailability();
  const usesFocus = () =>
    Boolean(settings()?.needsReply || settings()?.brief) &&
    tabs('focus') !== 'off';
  const focus = useEmailFocusQuery(
    () => connected() && usesFocus() && tabs('focus') === 'on'
  );
  const focusLetters = createMemo(() => focus.data ?? []);
  const toAnswer = createMemo(() => lettersToAnswer(focusLetters()));
  const focusStatus = (): HomeListStatus => {
    if (focus.data) return 'ready';
    return focus.error ? 'error' : 'loading';
  };
  const focusList = createMemo(() =>
    tabs('focus') === 'off'
      ? undefined
      : {
          status: focusStatus(),
          rows: toAnswer()
            .slice(0, rowLimit())
            .map((letter) => mailRow(letter, ownInboxes())),
          total: toAnswer().length,
          stale: Boolean(focus.data && focus.error),
          retry: () =>
            fireAndForget(
              focus.refetch({ requestPolicy: 'network-only' }),
              'home-mail-focus'
            ),
          brief: mailBrief(focusLetters(), format(new Date(), 'yyyy-MM-dd')),
        }
  );
  const incomingList = createMemo(
    (): MailList => ({
      status: incoming.status(),
      rows: incomingRows(),
      stale: incoming.stale(),
      retry: incoming.retry,
    })
  );

  const listState = (): HomeWidgetState | undefined => {
    const lists: MailList[] = [];
    if (settings()?.incoming) lists.push(incomingList());
    const focused = focusList();
    if (usesFocus() && focused) lists.push(focused);
    if (lists.some(({ status }) => status === 'error')) return 'error';
    if (lists.some(({ status }) => status === 'loading')) return undefined;
    return lists.some(({ rows }) => rows.length > 0) ? 'ready' : 'empty';
  };
  useWidgetState(
    ID,
    createMemo(() =>
      match(connection())
        .with('loading', () => undefined)
        .with('error', 'no_access', 'not_connected', (state) => state)
        .with('expired', () => 'not_connected' as const)
        .with('connected', listState)
        .exhaustive()
    )
  );

  const open = (id: string) => {
    const letter =
      focusLetters().find((entity) => entity.id === id) ??
      incoming.entities().find((entity) => entity.id === id);
    if (!letter) return;
    surface.count(ID, 'open_item');
    navigation.openEntity(letter);
  };

  return (
    <MailAssistantWidget
      connection={connection()}
      settings={settings() ?? {}}
      incoming={incomingList()}
      focus={focusList()}
      checkedAt={incoming.checkedAt()}
      onOpen={open}
      onOpenMail={() => navigation.openSection('mail')}
      onConnect={() => openSettings('Email')}
      onRetry={() => fireAndForget(inboxes.refetch(), 'home-mail-inboxes')}
      renderDraft={(row) => (
        <DraftAction row={row()} onOpen={() => open(row().id)} />
      )}
      controls={
        <WidgetSetupButton
          id={ID}
          setup={setup}
          rows={rowLimit()}
          onRows={(rows) => ({ mail: { rows } })}
          parts={(save) => [
            {
              label: 'homeWidgets.showIncoming',
              checked: settings()?.incoming ?? true,
              onChange: (incoming) => save({ mail: { incoming } }),
            },
            {
              label: 'homeWidgets.showNeedsReply',
              checked: settings()?.needsReply ?? true,
              onChange: (needsReply) => save({ mail: { needsReply } }),
            },
            {
              label: 'homeWidgets.showBrief',
              checked: settings()?.brief ?? true,
              onChange: (brief) => save({ mail: { brief } }),
            },
            ...(drafting().enabled
              ? [
                  {
                    label: 'homeWidgets.showDrafts' as const,
                    checked: settings()?.drafts ?? true,
                    onChange: (drafts: boolean) => save({ mail: { drafts } }),
                  },
                ]
              : []),
          ]}
        />
      }
    />
  );
}
