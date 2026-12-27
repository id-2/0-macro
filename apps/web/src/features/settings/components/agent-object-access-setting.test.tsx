import { t } from '@app/lib/i18n';
import { cleanup, render, screen, waitFor } from '@solidjs/testing-library';
import { QueryClient, QueryClientProvider } from '@tanstack/solid-query';
import userEvent from '@testing-library/user-event';
import { err, ok, type Result } from 'neverthrow';
import { For, type JSX } from 'solid-js';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { AgentObjectAccessSetting } from './agent-object-access-setting';

const mocks = vi.hoisted(() => ({ fetch: vi.fn(), failure: vi.fn() }));
vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: mocks.fetch }));
vi.mock('@core/component/Toast/Toast', () => ({
  toast: { failure: mocks.failure },
}));
vi.mock('@queries/auth/use-query-account', () => ({
  useQueryAccount: () => () => ({ userId: 'person', session: 1 }),
}));
vi.mock('@queries/team-agents/current-team-agents', () => ({
  useCurrentTeamAgents: () => ({
    agents: () => [
      { userId: 'mine', createdBy: 'person', status: 'ready' },
      { userId: 'theirs', createdBy: 'someone', status: 'ready' },
      { userId: 'gone', createdBy: 'person', status: 'released' },
    ],
  }),
}));
vi.mock('@app/features/agent-requests/primitives/object-names', () => ({
  agentName: (id: string) => `Agent ${id}`,
  useDocumentName: (id: () => string) => () => `Name of ${id()}`,
  useMessageSubject: (_: unknown, id: () => string) => () =>
    `Subject of ${id()}`,
}));
vi.mock('./settings-select', () => ({
  SettingsSelect: (props: {
    label: string;
    options: { id: string; name: string }[];
    value?: string;
    disabled?: boolean;
    onChange: (id: string) => void;
  }): JSX.Element => (
    <select
      aria-label={props.label}
      value={props.value}
      disabled={props.disabled}
      onChange={(event) => props.onChange(event.currentTarget.value)}
    >
      <For each={props.options}>
        {(option) => <option value={option.id}>{option.name}</option>}
      </For>
    </select>
  ),
}));

const grant = {
  id: 'g1',
  agentId: 'mine',
  objectKind: 'document',
  objectId: 'd1',
  taskId: 't1',
  expiresAt: null,
};
const denial = {
  id: 'x1',
  agentId: 'theirs',
  objectKind: 'email_message',
  objectId: 'm1',
  reason: 'external_model',
  decidedAt: '2026-12-27T00:00:00Z',
};

type Answer = Result<unknown, unknown>;
let answers: Record<string, Answer>;

beforeEach(() => {
  answers = {
    'GET defaults': ok([
      {
        agentId: 'mine',
        objectKind: 'document',
        level: 'hidden',
        externalModel: false,
      },
    ]),
    'GET grants': ok([grant]),
    'GET denials': ok([denial]),
    'PUT defaults': ok(null),
    'DELETE grants': ok(null),
  };
  mocks.fetch.mockImplementation(async (url: string, init: RequestInit) => {
    const [, resource] = /object-access\/(\w+)/.exec(url) ?? [];
    return answers[`${init.method} ${resource}`];
  });
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

function show() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  render(() => (
    <QueryClientProvider client={client}>
      <AgentObjectAccessSetting />
    </QueryClientProvider>
  ));
}

const level = (name: string) =>
  screen.findByRole<HTMLSelectElement>('combobox', { name });

it('lowers what one of the viewer’s agents may read', async () => {
  show();
  const mail = await level(
    t('agentObjectAccess.agentEmail', { agent: 'Agent mine' })
  );
  expect(mail.value).toBe('read_content');
  expect(
    (
      await level(
        t('agentObjectAccess.agentDocuments', { agent: 'Agent mine' })
      )
    ).value
  ).toBe('hidden');
  expect(screen.getAllByRole('combobox')).toHaveLength(2);

  await userEvent.selectOptions(mail, 'discover');
  await waitFor(() =>
    expect(mocks.fetch).toHaveBeenCalledWith(
      expect.stringMatching(/\/object-access\/defaults$/),
      expect.objectContaining({
        method: 'PUT',
        body: JSON.stringify({
          agentId: 'mine',
          objectKind: 'email_message',
          level: 'discover',
          externalModel: false,
        }),
      })
    )
  );
  await waitFor(() => expect(mail.value).toBe('discover'));
  expect(mocks.failure).not.toHaveBeenCalled();
});

it('says so when a level was not saved', async () => {
  answers['PUT defaults'] = err([{ code: 'SERVER_ERROR', message: '' }]);
  show();
  await userEvent.selectOptions(
    await level(t('agentObjectAccess.agentEmail', { agent: 'Agent mine' })),
    'hidden'
  );
  await waitFor(() => expect(mocks.failure).toHaveBeenCalledOnce());
});

it('shows no level it could not read', async () => {
  answers['GET defaults'] = err([{ code: 'SERVER_ERROR', message: '' }]);
  show();
  await screen.findByText(t('agentObjectAccess.levelsFailed'));
  expect(screen.queryByRole('combobox')).toBeNull();
});

it('takes back an approval and shows what was refused', async () => {
  show();
  await screen.findByText(/Subject of m1/);
  screen.getByText(t('agentObjectAccess.refusedExternalModel'), {
    exact: false,
  });
  await screen.findByText(/Name of d1/);
  await userEvent.click(
    screen.getByRole('button', { name: t('agentObjectAccess.revoke') })
  );
  await waitFor(() => expect(screen.queryByText(/Name of d1/)).toBeNull());
  expect(mocks.fetch).toHaveBeenCalledWith(
    expect.stringMatching(/\/object-access\/grants\/g1$/),
    expect.objectContaining({ method: 'DELETE' })
  );
});
