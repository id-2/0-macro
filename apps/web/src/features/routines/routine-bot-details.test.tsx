import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import { ChannelDirectoryProvider } from '@core/context/channels';
import type { AgentWithHarnessId } from '@queries/agents/agents';
import { agentKeys } from '@queries/agents/keys';
import { staticChannelDirectory } from '@queries/channel/directory';
import { directoryChannel } from '@queries/channel/tests/directory-channel';
import { queryClient } from '@queries/client';
import { render, screen } from '@solidjs/testing-library';
import { QueryClientProvider } from '@tanstack/solid-query';
import type { JSX } from 'solid-js';
import { afterAll, afterEach, beforeAll, expect, it, vi } from 'vitest';
import { RoutineDraftLine, RoutineMixedBotNotice } from './routine-bot-details';

const ME = 'macro|me@example.com';
vi.mock('@core/context/user', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@core/context/user')>()),
  useUserId: () => () => ME,
}));
vi.mock('@core/util/fetchWithToken', () => ({
  fetchWithToken: () => new Promise(() => {}),
}));

beforeAll(() => {
  setInterfaceLanguage('en');
});
afterAll(() => {
  setInterfaceLanguage(DEFAULT_LANGUAGE);
});
afterEach(() => {
  queryClient.clear();
});

function show(view: () => JSX.Element) {
  render(() => (
    <QueryClientProvider client={queryClient}>
      <ChannelDirectoryProvider
        directory={staticChannelDirectory(() => [
          directoryChannel('c1', { name: 'general' }),
        ])}
      >
        {view()}
      </ChannelDirectoryProvider>
    </QueryClientProvider>
  ));
}

function agent(id: string, name: string, owner: string, personal: boolean) {
  return {
    bot: { id, name, handle: id, owner: { type: 'user', user_id: owner } },
    personal,
    instructions: '',
    mcp: { scope: 'owner_connections' },
    channel_scope: 'all',
    channel_ids: [],
  } as unknown as AgentWithHarnessId;
}

it('says why a routine with the viewer’s bot and other steps has no trial', () => {
  queryClient.setQueryData(agentKeys.list.queryKey, [
    agent('coder', 'Coder', ME, false),
    agent('mail', 'Mail helper', ME, true),
  ]);
  show(() => <RoutineMixedBotNotice agentIds={['coder', 'mail']} />);

  const notice = screen.getByRole('region', {
    name: 'No trial run for this routine',
  });
  expect(notice.textContent).toContain('beside those of Mail helper');
  expect(notice.textContent).toContain(
    'once you answer, Mail helper finishes and the steps after it run'
  );
});

it('says nothing about agents that are not the viewer’s personal bots', () => {
  queryClient.setQueryData(agentKeys.list.queryKey, [
    agent('coder', 'Coder', ME, false),
    agent('theirs', 'Theirs', 'macro|ada@example.com', true),
  ]);
  show(() => <RoutineMixedBotNotice agentIds={['coder', 'theirs']} />);

  expect(screen.queryByRole('region')).toBeNull();
});

it('names the channel a trial would have written to', () => {
  show(() => (
    <RoutineDraftLine
      draft={{
        type: 'send_message',
        summary: 'Отправить сообщение (channel:c1): Lunch',
        about: { subject: 'Lunch' },
        recipients: ['channel:c1'],
      }}
    />
  ));

  expect(
    screen.getByText('Send messages and make calls · To: #general · Lunch')
  ).toBeTruthy();
});
