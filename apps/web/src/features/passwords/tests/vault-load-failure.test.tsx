import { ThrownResultError } from '@core/util/result';
import { cleanup, render, waitFor } from '@solidjs/testing-library';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { afterEach, expect, it } from 'vitest';
import {
  type PasswordSource,
  PasswordsProvider,
} from '../context/passwords-context';
import { createVault, type VaultController } from '../primitives/vault';
import { createFakePasswordSource } from './fake-source';
import { FIXTURE_SCOPE, noImport } from './fixture-scope';

afterEach(cleanup);

function mountVault(source: PasswordSource) {
  let controller: VaultController | undefined;
  function Probe() {
    controller = createVault();
    return null;
  }
  render(() => (
    <QueryClientProvider
      client={
        new QueryClient({ defaultOptions: { queries: { retry: false } } })
      }
    >
      <PasswordsProvider
        value={{
          scope: FIXTURE_SCOPE,
          source,
          recipients: () => [],
          recipientsLoading: () => false,
          recipientsError: () => false,
          writeClipboard: async () => {},
          displayName: (accountId) => accountId,
          ...noImport(),
        }}
      >
        <Probe />
      </PasswordsProvider>
    </QueryClientProvider>
  ));
  if (!controller) throw new Error('Fixture controller missing');
  return controller;
}

it.each([
  ['NOT_FOUND', 'noVault'],
  // A refusal reads as the same reason as a missing vault.
  ['FORBIDDEN', 'noVault'],
  ['vault_unavailable', 'providerUnavailable'],
  ['NETWORK_ERROR', 'unreachable'],
  ['SERVER_ERROR', 'failed'],
] as const)(
  'blocks a vault whose first list read fails with %s as %s',
  async (code, reason) => {
    const source = createFakePasswordSource();
    source.list = () =>
      Promise.reject(new ThrownResultError([{ code, message: code }]));
    const vault = mountVault(source);

    await waitFor(() => expect(vault.blocked()).toBe(reason));
    expect(vault.loadedItems()).toEqual([]);
  }
);

it('is not blocked while the list loads or once it has loaded empty', async () => {
  const vault = mountVault(createFakePasswordSource());
  expect(vault.blocked()).toBeUndefined();

  await waitFor(() => expect(vault.items.isSuccess).toBe(true));
  expect(vault.blocked()).toBeUndefined();
  expect(vault.loadedItems()).toEqual([]);
});

it('keeps a loaded list through a failed reload, and drops it with the open item once access is lost', async () => {
  const source = createFakePasswordSource();
  const saved = await source.save(
    undefined,
    undefined,
    {
      name: 'Account',
      kind: 'login',
      url: '',
      folderId: null,
      favorite: false,
      private: false,
      values: {
        username: 'private-account',
        password: 'private-value',
        notes: '',
        fields: [],
      },
    },
    '019a0000-0000-7000-8000-000000000041'
  );
  if (saved.isErr()) throw new Error('Fixture save failed');
  const list = source.list;
  let failure: ThrownResultError | undefined;
  source.list = () => (failure ? Promise.reject(failure) : list());
  const vault = mountVault(source);
  await waitFor(() => expect(vault.loadedItems()).toHaveLength(1));
  vault.select(saved.value);
  await vault.reveal();
  expect(vault.values()?.password).toBe('private-value');

  // A server error on reload: the list on screen stays.
  failure = new ThrownResultError([
    { code: 'SERVER_ERROR', message: 'Server error' },
  ]);
  await vault.items.refetch();
  expect(vault.items.isError).toBe(true);
  expect(vault.blocked()).toBeUndefined();
  expect(vault.selected()?.id).toBe(saved.value.id);

  // The vault now answers as it does for an account outside the team.
  failure = new ThrownResultError([
    { code: 'NOT_FOUND', message: 'Resource not found' },
  ]);
  await vault.items.refetch();
  await waitFor(() => expect(vault.blocked()).toBe('noVault'));
  await waitFor(() => expect(vault.selection()).toBeUndefined());
  expect(vault.values()).toBeUndefined();
  expect(vault.loadedItems()).toEqual([]);
  expect(vault.loadedFolders()).toEqual([]);
});

it('drops a loaded list the same way when a reload is refused with 403', async () => {
  const source = createFakePasswordSource();
  const saved = await source.save(
    undefined,
    undefined,
    {
      name: 'Account',
      kind: 'login',
      url: '',
      folderId: null,
      favorite: false,
      private: false,
      values: {
        username: 'private-account',
        password: 'private-value',
        notes: '',
        fields: [],
      },
    },
    '019a0000-0000-7000-8000-000000000042'
  );
  if (saved.isErr()) throw new Error('Fixture save failed');
  const list = source.list;
  let failure: ThrownResultError | undefined;
  source.list = () => (failure ? Promise.reject(failure) : list());
  const vault = mountVault(source);
  await waitFor(() => expect(vault.loadedItems()).toHaveLength(1));
  vault.select(saved.value);

  failure = new ThrownResultError([
    { code: 'FORBIDDEN', message: 'Forbidden' },
  ]);
  await vault.items.refetch();
  await waitFor(() => expect(vault.blocked()).toBe('noVault'));
  await waitFor(() => expect(vault.selection()).toBeUndefined());
  expect(vault.loadedItems()).toEqual([]);
  expect(vault.loadedFolders()).toEqual([]);
});
