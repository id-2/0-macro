import { cleanup, render, waitFor } from '@solidjs/testing-library';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import { afterEach, expect, it } from 'vitest';
import {
  type PasswordSource,
  PasswordsProvider,
} from '../context/passwords-context';
import { createVault, type VaultController } from '../primitives/vault';
import {
  createFakePasswordSource,
  type FakePasswordSource,
} from './fake-source';
import { FIXTURE_SCOPE, noImport } from './fixture-scope';

afterEach(cleanup);

function mountVault(source: FakePasswordSource) {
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
          metadata: source.metadata,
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
  ['failed', () => Promise.reject(new Error('Server error'))],
  ['unreachable', () => Promise.reject('unreachable')],
  ['providerUnavailable', () => Promise.reject('serviceUnavailable')],
] as const)(
  'blocks a vault whose first list read fails as %s',
  async (reason, fail) => {
    const source = createFakePasswordSource();
    source.list = fail;
    const vault = mountVault(source);

    await waitFor(() => expect(vault.blocked()).toBe(reason));
    expect(vault.loadedItems()).toEqual([]);
  }
);

it('is not blocked while the list loads or once it has loaded empty', async () => {
  const vault = mountVault(createFakePasswordSource());
  expect(vault.blocked()).toBeUndefined();

  await waitFor(() => expect(vault.itemsPending()).toBe(false));
  expect(vault.blocked()).toBeUndefined();
  expect(vault.loadedItems()).toEqual([]);
});

it('keeps a loaded list through a failed reload and reports the connection problem', async () => {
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
  let failure: Error | 'unreachable' | undefined;
  source.list = () => (failure ? Promise.reject(failure) : list());
  const vault = mountVault(source);
  await waitFor(() => expect(vault.loadedItems()).toHaveLength(1));
  vault.select(saved.value);
  await vault.reveal();
  expect(vault.values()?.password).toBe('private-value');

  // A server error on reload: the list on screen and the open item stay.
  failure = new Error('Server error');
  await vault.refreshList();
  expect(vault.itemsFailed()).toBe(false);
  expect(vault.blocked()).toBeUndefined();
  expect(vault.selected()?.id).toBe(saved.value.id);
  expect(vault.values()?.password).toBe('private-value');

  // No answer on reload: the list stays, and the connection problem is reported.
  failure = 'unreachable';
  await vault.refreshList();
  expect(vault.connectionProblem()).toBe('unreachable');
  expect(vault.blocked()).toBeUndefined();
  expect(vault.loadedItems()).toHaveLength(1);
  expect(vault.selected()?.id).toBe(saved.value.id);
});

it('keeps a loaded list when a reload answers with service unavailability', async () => {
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
  let failure: 'serviceUnavailable' | undefined;
  source.list = () => (failure ? Promise.reject(failure) : list());
  const vault = mountVault(source);
  await waitFor(() => expect(vault.loadedItems()).toHaveLength(1));
  vault.select(saved.value);

  failure = 'serviceUnavailable';
  await vault.refreshList();
  expect(vault.connectionProblem()).toBe('serviceUnavailable');
  expect(vault.blocked()).toBeUndefined();
  expect(vault.loadedItems()).toHaveLength(1);
  expect(vault.selected()?.id).toBe(saved.value.id);
});
