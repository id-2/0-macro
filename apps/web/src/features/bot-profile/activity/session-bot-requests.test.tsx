import type { BotProposal } from '@app/features/agents-view/core/bot-proposal';
import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { ChannelDirectoryProvider } from '@core/context/channels';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { staticChannelDirectory } from '@queries/channel/directory';
import { directoryChannel } from '@queries/channel/tests/directory-channel';
import { queryClient } from '@queries/client';
import type { TurnState } from '@service-agent-fold/generated/types';
import type { ActionRequest } from '@service-agent-harness/generated/schemas';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@solidjs/testing-library';
import { QueryClientProvider } from '@tanstack/solid-query';
import { ok } from 'neverthrow';
import { createSignal } from 'solid-js';
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  expect,
  it,
  vi,
} from 'vitest';
import type { ActionDetails } from '../core/activity';
import { SessionBotRequests } from './session-bot-requests';

vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));

const CHANNEL = directoryChannel('channel-1', { name: 'general' });

const PROPOSAL: BotProposal = {
  id: 'p1',
  bot_id: 'bot-1',
  change: { kind: 'edit_bot', instructions: 'Sort mail and tasks.' },
  previous: { instructions: 'Sort my mail.' },
};

function request(id: string, sessionId: string): ActionRequest {
  return {
    id,
    sessionId,
    botId: 'bot-1',
    actionType: 'send_message',
    operation: 'SendChannelMessage',
    summary: 'Send a message',
    details: {},
    recipients: ['channel:channel-1'],
    content: { message: `From ${sessionId}` },
    status: 'pending',
    createdAt: new Date().toISOString(),
    expiresAt: new Date(Date.now() + 3_600_000).toISOString(),
  };
}

let requests: (ActionRequest & { details?: ActionDetails })[];
let proposals: BotProposal[];
const sent: string[] = [];

beforeAll(() => {
  setInterfaceLanguage('en');
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});
beforeEach(() => {
  requests = [];
  proposals = [];
  sent.length = 0;
  vi.mocked(fetchWithToken).mockImplementation(async (url, init) => {
    const path = String(url);
    if (path.includes('/bots/proposals')) return ok(proposals);
    if (init?.method === 'POST') {
      sent.push(`${path.replace(/^.*(?=\/bots\/)/, '')} ${init.body}`);
      requests = [];
      return ok({});
    }
    return ok(requests);
  });
});
afterEach(() => {
  cleanup();
  queryClient.clear();
});

function open(
  initial: TurnState = 'idle',
  botId: string | undefined = 'bot-1'
) {
  const [turn, setTurn] = createSignal(initial);
  render(() => (
    <QueryClientProvider client={queryClient}>
      <ChannelDirectoryProvider
        directory={staticChannelDirectory(() => [CHANNEL])}
      >
        <SessionBotRequests botId={botId} sessionId="session-1" turn={turn()} />
      </ChannelDirectoryProvider>
    </QueryClientProvider>
  ));
  return setTurn;
}

const cards = () => screen.queryAllByRole('article');

it('shows what this conversation asks and sends the answer', async () => {
  requests = [request('r1', 'session-1'), request('r2', 'session-2')];
  open();

  await waitFor(() => expect(cards()).toHaveLength(1));
  expect(cards()[0]?.textContent).toContain('From session-1');
  expect(cards()[0]?.textContent).toContain('To: #general');

  fireEvent.click(screen.getByRole('button', { name: 'Approve' }));
  await waitFor(() => expect(cards()).toHaveLength(0));
  expect(sent).toEqual(['/bots/bot-1/action-requests/r1 {"answer":"approve"}']);
});

it('says which website the bot wants to open', async () => {
  requests = [
    {
      ...request('r1', 'session-1'),
      actionType: 'read',
      operation: 'WebFetch',
      summary: 'Открыть веб-страницу (web:news.example.com)',
      details: { special: 'open_page' },
      recipients: ['web:news.example.com'],
      content: { url: 'https://news.example.com/today' },
    },
  ];
  open();

  const card = await screen.findByRole('article', { name: 'Open a web page' });
  expect(card.textContent).toContain('Website: news.example.com');
  expect(card.textContent).not.toContain('To:');
  expect(within(card).getByText('Address').tagName).toBe('DT');
});

it('sends a refusal', async () => {
  requests = [request('r1', 'session-1')];
  open();

  fireEvent.click(await screen.findByRole('button', { name: 'Reject' }));
  await waitFor(() => expect(cards()).toHaveLength(0));
  expect(sent).toEqual(['/bots/bot-1/action-requests/r1 {"answer":"deny"}']);
});

it('shows a proposed change to the bot', async () => {
  proposals = [PROPOSAL];
  open('running');

  expect(await screen.findByText('Sort mail and tasks.')).toBeTruthy();
});

it('leaves a request to the held call while the bot works, and shows what is left after', async () => {
  requests = [request('r1', 'session-1'), request('r2', 'session-1')];
  const setTurn = open('running');
  await waitFor(() =>
    expect(queryClient.getQueryCache().getAll().at(0)?.state.status).toBe(
      'success'
    )
  );
  expect(cards()).toHaveLength(0);

  // The first was answered in the conversation; the list read before still
  // names it.
  requests = [request('r2', 'session-1')];
  setTurn('idle');
  expect(cards()).toHaveLength(0);
  await waitFor(() => expect(cards()).toHaveLength(1));
  expect(cards()[0]?.dataset.actionRequest).toBe('r2');
});

it('asks nothing about an agent that is not the viewer’s bot', () => {
  open('idle', '');

  expect(fetchWithToken).not.toHaveBeenCalled();
});
