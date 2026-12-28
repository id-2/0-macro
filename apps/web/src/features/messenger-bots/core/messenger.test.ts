import { DEFAULT_LANGUAGE, setInterfaceLanguage } from '@app/lib/i18n';
import type { MessengerBotAccount } from '@service-storage/generated/schemas/messengerBotAccount';
import type { MessengerBotDescriptor } from '@service-storage/generated/schemas/messengerBotDescriptor';
import { afterEach, beforeEach, expect, it } from 'vitest';
import {
  botFacts,
  connectFailure,
  MESSENGERS,
  messengerStatus,
  sidebarState,
} from './messenger';

beforeEach(() => setInterfaceLanguage('en'));
afterEach(() => setInterfaceLanguage(DEFAULT_LANGUAGE));

const telegram: MessengerBotDescriptor = {
  provider: 'telegram',
  fields: [{ name: 'token', secret: true }],
  listsChats: false,
  reportsEdits: true,
  reportsDeletions: false,
  capabilities: {
    textLimitBytes: 65_536,
    textLimitChars: 4096,
    attachmentLimitBytes: 1,
    attachmentTypes: [],
    maxAttachments: 1,
    mutationWindowSeconds: 600,
    mutations: [],
  },
};
const account: MessengerBotAccount = {
  id: 'a',
  userId: 'macro|a@example.test',
  provider: 'telegram',
  server: 'https://api.example.test',
  botId: '1',
  name: 'Bot',
  state: 'connected',
  generation: 1,
  connectedAt: '2026-12-01T00:00:00Z',
};

const read = (
  messengers: MessengerBotDescriptor[],
  accounts: MessengerBotAccount[] = []
) => ({ isPending: false, data: { messengers, accounts } });

it('keeps checking, unknown, off and not connected apart', () => {
  const kind = (state: Parameters<typeof messengerStatus>[1]) =>
    messengerStatus('telegram', state).kind;
  expect(kind({ isPending: true, data: undefined })).toBe('checking');
  expect(kind({ isPending: false, data: undefined })).toBe('unknown');
  expect(kind(read([]))).toBe('off');
  // A bot connected before the messenger was turned off can still be ended.
  expect(messengerStatus('telegram', read([], [account]))).toEqual({
    kind: 'off',
    account,
  });
  expect(kind(read([telegram]))).toBe('not-connected');
  expect(kind(read([telegram], [account]))).toBe('connected');
  // Another messenger's bot says nothing about this one.
  expect(kind(read([telegram], [{ ...account, provider: 'max' }]))).toBe(
    'not-connected'
  );
});

it('tells a refused token from a bot the person disconnected', () => {
  const state = (value: MessengerBotAccount['state']) =>
    sidebarState(
      messengerStatus(
        'telegram',
        read([telegram], [{ ...account, state: value }])
      )
    );
  expect(state('signed_out')).toBe('signed-out');
  expect(state('disconnected')).toBe('not-connected');
});

it('states every fact for every messenger, with the server’s limit', () => {
  for (const provider of MESSENGERS) {
    const facts = botFacts({ ...telegram, provider }, provider, 'Name');
    expect(facts.map((fact) => fact.id)).toEqual([
      'owner',
      'access',
      'sync',
      'history',
      'limits',
      'disconnect',
    ]);
    expect(facts.find((fact) => fact.id === 'limits')?.text).toContain('4,096');
  }
});

it('answers an unknown refusal without inventing a reason', () => {
  expect(connectFailure('messenger_refused', 'max', 'MAX')).toBe(
    connectFailure(undefined, 'max', 'MAX')
  );
  expect(connectFailure('token_refused', 'max', 'MAX')).not.toBe(
    connectFailure(undefined, 'max', 'MAX')
  );
});
