import { type Page, test } from '@playwright/test';
import type { HomeWidgetId } from '../../../src/features/home/bento/types';
import type { FoldedMessage } from '../../../src/lib/service-clients/service-agent-fold/generated/types';
import type { ControlRequest } from '../../../src/lib/service-clients/service-agent-harness/generated/schemas';
import type {
  HomeLayout,
  HomeSurfaceReport,
  HomeWidgetSettings,
  HomeWidgetSettingsPatch,
} from '../../../src/lib/service-clients/service-auth/generated/schemas';
import type { DraftReplyResponse } from '../../../src/lib/service-clients/service-email/generated/schemas';
import type { SoupItemFieldsFragment } from '../../../src/lib/service-clients/service-storage/graphql/generated/graphql';
import { routeFlagPig } from '../../flagpig-fake';

const VIEWER = 'macro|viewer@example.com';
const LINK_ID = '01a2f000-0000-7000-8000-000000000001';
const EPOCH = new Date(0).toISOString();
const BACKEND_PATH =
  /^\/(agent-harness|auth|cognition|connection-gateway|contacts|dss|email|notification|static-file)\//;

const minutesAgo = (minutes: number) =>
  new Date(Date.now() - minutes * 60_000).toISOString();

const inbox = (needsReauth: boolean) => ({
  id: LINK_ID,
  rox_id: VIEWER,
  fusionauth_user_id: 'viewer',
  email_address: 'viewer@example.com',
  provider: 'GMAIL',
  is_own: true,
  is_primary: true,
  is_sync_active: true,
  removing: false,
  needs_reauth: needsReauth,
  needs_calendar_permission: false,
  calendar_disabled: false,
  has_calendar_data: false,
  sync_status: 'UP_TO_DATE',
  settings: {},
  created_at: EPOCH,
  updated_at: EPOCH,
});

const shared = {
  frecencyScore: null,
  isFavorited: false,
  properties: [],
  notifications: [],
  viewedAt: null,
};

export type StubLetter = {
  id: string;
  subject: string;
  sender: string;
  minutes: number;
  needsReply?: boolean;
  needsFollowUp?: boolean;
  dueOn?: string;
};

function letter(stub: StubLetter) {
  const at = minutesAgo(stub.minutes);
  return {
    ...shared,
    __typename: 'GraphqlSoupEmailThread',
    id: stub.id,
    entityType: 'EMAIL_THREAD',
    displayName: stub.subject,
    emailName: stub.subject,
    providerId: null,
    linkId: LINK_ID,
    ownerId: VIEWER,
    inboxVisible: true,
    hasReceivedMail: true,
    isRead: false,
    isSignal: true,
    isImportant: false,
    isDraft: false,
    projectId: null,
    createdAt: at,
    updatedAt: at,
    latestInboundMessageTs: at,
    latestOutboundMessageTs: null,
    latestNonSpamMessageTs: at,
    reminderReturnedAt: null,
    participants: [
      {
        contactId: null,
        linkId: LINK_ID,
        name: stub.sender,
        email: 'sender@example.com',
        sfsPhotoUrl: null,
      },
    ],
    attachments: [],
    labels: [],
    snippet: null,
    senderEmail: 'sender@example.com',
    senderName: stub.sender,
    senderPhotoUrl: null,
  } satisfies Partial<SoupItemFieldsFragment> & Record<string, unknown>;
}

const focusLetter = (stub: StubLetter) => ({
  ...letter(stub),
  focus: {
    category: 'CORRESPONDENCE',
    importance: 'HIGH',
    needsReply: stub.needsReply ?? false,
    needsFollowUp: stub.needsFollowUp ?? false,
    importanceTrend: null,
    dueOn: stub.dueOn ?? null,
  },
});

export type StubSession = {
  id: string;
  name: string;
  minutes: number;
  turnState?: 'blocked' | 'running';
  messages: FoldedMessage[];
  canEdit?: boolean;
  /** The server refuses the session's history. */
  refused?: boolean;
};

const session = (stub: StubSession) => ({
  ...shared,
  __typename: 'GraphqlSoupAgentSession',
  id: stub.id,
  entityType: 'AGENT_SESSION',
  displayName: stub.name,
  sessionName: stub.name,
  archivedBy: null,
  archivedAt: null,
  ownerId: VIEWER,
  botId: null,
  harness: 'in-memory',
  repoUrl: null,
  repoBranch: null,
  pullRequestUrl: null,
  workingBranch: null,
  pullRequestState: null,
  pullRequestId: null,
  turnState: stub.turnState ?? 'idle',
  bot: null,
  threadId: null,
  source: null,
  visibility: 'private',
  ownerFollows: true,
  status: 'idle',
  createdAt: minutesAgo(stub.minutes + 30),
  updatedAt: minutesAgo(stub.minutes),
});

type Part = FoldedMessage['parts'][number];

export const message = (
  turn: number,
  author: 'user' | 'agent',
  text: string,
  extra: { parts?: Part[]; stop?: FoldedMessage['stop'] } = {}
): FoldedMessage => ({
  agentSessionId: 'session',
  key: `${turn}:${author}`,
  turn,
  author:
    author === 'user' ? { kind: 'user', userId: VIEWER } : { kind: 'agent' },
  requestId: null,
  parts: [{ kind: 'text', text }, ...(extra.parts ?? [])],
  stop: extra.stop ?? null,
  pending: false,
  segments: [],
  phase: null,
  postedAt: null,
});

export type StubState = {
  inboxes: 'connected' | 'expired' | 'none' | 'refused' | 'broken';
  letters: StubLetter[];
  sessions: StubSession[];
  settings: Required<{
    [K in keyof HomeWidgetSettings]: Required<
      NonNullable<HomeWidgetSettings[K]>
    >;
  }>;
  draft: DraftReplyResponse | 'fail';
};

export type StubServer = {
  state: StubState;
  drafts: string[];
  prompts: { sessionId: string; request: ControlRequest }[];
  patches: HomeWidgetSettingsPatch[];
  reports: HomeSurfaceReport[];
  /** Requests that would send a letter. */
  sent: string[];
  errors: string[];
};

/** The widgets these tests are not about. */
const HIDDEN: HomeWidgetId[] = [
  'mac-status',
  'ask-rox',
  'recent-sessions',
  'shortcuts',
  'video-lessons',
  'drive-pinned',
  'drive-recent',
  'team-chats',
  'my-tasks',
  'agents-mail',
  'pinned-bases',
  'crm-pipeline',
  'today-calendar',
  'feed',
];

const LAYOUT: HomeLayout = {
  widgets: [
    { id: 'mail-assistant', enabled: true, span: '1/2' },
    { id: 'session-review', enabled: true, span: '1/2' },
    ...HIDDEN.map((id) => ({ id, enabled: false, span: '1/2' as const })),
  ],
};

const SENDS_MAIL = /\/(send|schedule)\b|SendEmail|ScheduleEmail/;

/**
 * Answers the two widgets' reads from memory, and records every write. A
 * setting that is saved is served again after a reload.
 */
export async function stubServer(
  page: Page,
  state: StubState,
  flags: Record<string, boolean> = {}
): Promise<StubServer> {
  const server: StubServer = {
    state,
    drafts: [],
    prompts: [],
    patches: [],
    reports: [],
    sent: [],
    errors: [],
  };
  page.on('pageerror', (error) => server.errors.push(error.message));
  await page.routeWebSocket('**', (socket) => socket.close());
  await page.route('**/*', async (route) => {
    const request = route.request();
    const url = new URL(request.url());
    const method = request.method();
    if (url.origin !== new URL(test.info().project.use.baseURL!).origin) {
      await route.abort();
      return;
    }
    if (!BACKEND_PATH.test(url.pathname)) {
      await route.fulfill({ response: await route.fetch() });
      return;
    }
    const { pathname } = url;
    if (method !== 'GET' && SENDS_MAIL.test(pathname))
      server.sent.push(pathname);

    if (pathname.endsWith('/home-layout')) {
      await route.fulfill({ json: { canEditTeam: false, personal: LAYOUT } });
      return;
    }
    if (pathname === '/auth/user/home-widgets') {
      if (method === 'PATCH') {
        const patch: HomeWidgetSettingsPatch = request.postDataJSON();
        server.patches.push(patch);
        Object.assign(state.settings.mail, patch.mail);
        Object.assign(state.settings.sessions, patch.sessions);
        Object.assign(state.settings.tracking, patch.tracking);
        await route.fulfill({ json: state.settings });
        return;
      }
      await route.fulfill({
        json: { settings: state.settings, surfaces: [], actions: [] },
      });
      return;
    }
    if (pathname === '/auth/user/home-widgets/report') {
      server.reports.push(request.postDataJSON());
      await route.fulfill({ status: 204 });
      return;
    }
    if (pathname === '/email/email/links') {
      if (state.inboxes === 'refused' || state.inboxes === 'broken') {
        await route.fulfill({
          status: state.inboxes === 'refused' ? 403 : 500,
          json: { message: 'no' },
        });
        return;
      }
      const links =
        state.inboxes === 'none' ? [] : [inbox(state.inboxes === 'expired')];
      await route.fulfill({ json: { links } });
      return;
    }
    const draft = /^\/email\/email\/threads\/([^/]+)\/draft-reply$/.exec(
      pathname
    );
    if (draft && method === 'POST') {
      server.drafts.push(decodeURIComponent(draft[1]!));
      await (state.draft === 'fail'
        ? route.fulfill({ status: 500, json: {} })
        : route.fulfill({ json: state.draft }));
      return;
    }
    const agent = /^\/agent-harness\/agent-sessions\/([^/]+)(\/.*)?$/.exec(
      pathname
    );
    const known = state.sessions.find(({ id }) => id === agent?.[1]);
    if (agent && known) {
      if (known.refused) {
        await route.fulfill({ status: 401, json: { message: 'no' } });
        return;
      }
      if (agent[2] === '/log/folded') {
        await route.fulfill({ json: { messages: known.messages } });
        return;
      }
      if (agent[2] === '/control' && method === 'POST') {
        const control: ControlRequest = request.postDataJSON();
        server.prompts.push({ sessionId: known.id, request: control });
        await route.fulfill({ json: { status: 'accepted' } });
        return;
      }
      if (!agent[2]) {
        await route.fulfill({
          json: { id: known.id, canEdit: known.canEdit ?? true },
        });
        return;
      }
    }
    if (pathname === '/dss/items/soup/graphql') {
      const body: {
        operationName: string;
        variables: { input?: { initial?: { emailView?: string } } };
      } = request.postDataJSON();
      if (SENDS_MAIL.test(body.operationName))
        server.sent.push(body.operationName);
      if (body.operationName === 'EmailFocus') {
        await route.fulfill({
          json: {
            data: {
              user: { id: VIEWER, emailFocus: state.letters.map(focusLetter) },
            },
          },
        });
        return;
      }
      if (body.operationName === 'SoupPreviewPage') {
        const items =
          body.variables.input?.initial?.emailView === 'INBOX'
            ? state.letters.map(letter)
            : state.sessions.map(session);
        await route.fulfill({
          json: {
            data: {
              user: {
                id: VIEWER,
                soup: { items, stamps: [], nextCursor: null },
              },
            },
          },
        });
        return;
      }
    }
    await route.fulfill({ json: method === 'GET' ? [] : {} });
  });
  await routeFlagPig(page, {
    'disable-browser-turso-cache': true,
    'enable-email-focus': true,
    'enable-email-draft-reply': true,
    ...flags,
  });
  return server;
}
