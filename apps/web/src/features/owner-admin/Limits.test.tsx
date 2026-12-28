import { chooseSelectOption } from '@app/features/settings/tests/select-helpers';
/** @vitest-environment jsdom */
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { OwnerAdminClient, OwnerCommand } from './client';
import { Limits } from './Limits';
import { OwnerAdminProvider } from './OwnerAdmin';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

beforeEach(() => {
  vi.stubGlobal(
    'matchMedia',
    vi.fn(() => ({
      matches: false,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }))
  );
  // Passkey ceremony stub: the console performs the real WebAuthn call, and
  // the test supplies a signed assertion through this seam.
  Object.defineProperty(navigator, 'credentials', {
    configurable: true,
    value: {
      get: vi.fn(async () => ({
        id: 'cred-1',
        response: {
          clientDataJSON: new Uint8Array([1, 2]).buffer,
          authenticatorData: new Uint8Array([3]).buffer,
          signature: new Uint8Array([4, 5]).buffer,
        },
      })),
    },
  });
});

const DAILY_CAP = { id: 'daily-cap', level: 'account', subject: 'spend' };

const POLICY_PAGE = {
  version: 3,
  current_version: 3,
  revision: 7,
  live: {
    rules: [
      { id: 'daily-cap', level: 'account', subject: 'spend', effect: 'limit' },
    ],
  },
  draft: null,
  history: [
    {
      version: 3,
      revision: 7,
      published_at: '2026-12-14T00:00:00Z',
      rollback_of: null,
    },
    {
      version: 2,
      revision: 5,
      published_at: '2026-12-01T00:00:00Z',
      rollback_of: null,
    },
  ],
};

function mockClient(
  overrides: Partial<OwnerAdminClient> = {}
): OwnerAdminClient {
  return {
    fetchSession: async () => ({
      owner_account_id: 'owner-1',
      csrf_token: 'csrf-1',
    }),
    readDomain: async () => POLICY_PAGE,
    fetchAudit: async () => ({ events: [], next_before: null }),
    previewCommand: async () => {
      throw new Error('preview not stubbed');
    },
    executeCommand: async () => {
      throw new Error('execute not stubbed');
    },
    downloadExport: async () => ({}),
    ...overrides,
  };
}

function renderLimits(client: OwnerAdminClient) {
  return render(() => (
    <OwnerAdminProvider client={client} initialSection="rules">
      <Limits />
    </OwnerAdminProvider>
  ));
}

describe('policy draft commands', () => {
  it('preserves advanced document fields when editing a rule visually', async () => {
    const policy = {
      time_zone: 'UTC',
      models: [{ id: 'model-a', family: 'a', routes: [] }],
      memberships: [],
      rules: [
        {
          id: 'plan-rule',
          level: 'plan',
          subject: 'pro',
          access: 'included',
          model: 'model-a',
          limits: [],
        },
      ],
    };
    const previewCommand = vi.fn(async () => {
      throw new Error('stop at preview');
    });
    renderLimits(
      mockClient({
        readDomain: async () => ({ ...POLICY_PAGE, live: policy }),
        previewCommand,
      })
    );
    await waitFor(() =>
      screen.getByRole('button', { name: 'Изменить правило plan-rule' })
    );
    fireEvent.click(
      screen.getByRole('button', { name: 'Изменить правило plan-rule' })
    );
    chooseSelectOption(screen.getByLabelText('Уровень доступа'), 'Бесплатный');
    fireEvent.click(screen.getByRole('button', { name: 'Внести в черновик' }));
    fireEvent.click(screen.getByRole('button', { name: 'Сохранить черновик' }));
    await waitFor(() => expect(previewCommand).toHaveBeenCalledOnce());
    expect(previewCommand).toHaveBeenCalledWith(
      expect.anything(),
      'csrf-1',
      expect.objectContaining({
        action: {
          kind: 'change',
          domain: 'policy',
          input: {
            action: 'draft',
            expected_version: 3,
            expected_revision: 7,
            policy: {
              ...policy,
              rules: [{ ...policy.rules[0], access: 'free' }],
            },
          },
        },
      })
    );
  });
  it('edits a draft after confirmation under a new command id', async () => {
    const seenCommands: OwnerCommand[] = [];
    const client = mockClient({
      previewCommand: async (_ctx, _csrf, command) => {
        seenCommands.push(command);
        return {
          preview_id: `preview-${seenCommands.length}`,
          command,
          version: 3,
          challenge: 'Y2hhbGxlbmdl',
          rp_id: 'localhost',
          user_verification: 'required',
          allow_credentials: ['Y3JlZA'],
          expires_at: '2026-12-16T00:00:00Z',
          before: { generation: 3 },
          after: { generation: 4 },
          next_before: null,
        };
      },
      executeCommand: async (_ctx, _csrf, input) => ({
        command_id: input.command.command_id,
        target_id: 'policy',
        generation: 4,
        result: { published: true },
      }),
    });
    renderLimits(client);
    // Wait for loaded data (the live rule id), not a static heading: headings
    // render before admission resolves, the editor query must not race load.
    await waitFor(() => {
      expect(
        screen.getByRole('button', { name: 'Изменить правило daily-cap' })
      ).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Режим JSON' }));
    const editor = screen.getByLabelText('Черновик политики в JSON');
    fireEvent.input(editor, {
      target: { value: JSON.stringify({ rules: [DAILY_CAP] }) },
    });
    fireEvent.click(screen.getByText('Сохранить черновик'));
    await waitFor(() => {
      expect(screen.getByText('Предварительный эффект')).toBeTruthy();
    });
    fireEvent.click(screen.getByLabelText(/Подтверждаю именно/));
    const apply = screen.getByText('Применить с ключом');
    // The command runs only with explicit confirmation: wait until the
    // control reflects it, so apply never fires on an unconfirmed draft.
    await waitFor(() => {
      expect((apply as HTMLButtonElement).disabled).toBe(false);
    });
    fireEvent.click(apply);
    await waitFor(() => {
      expect(screen.getByText(/Применено и записано/)).toBeTruthy();
    });
    expect(seenCommands).toHaveLength(1);
    const firstId = seenCommands[0].command_id;
    expect(firstId.length).toBeGreaterThan(0);

    // Editing after confirmation starts over with a fresh command id: the
    // confirmed preview is never silently extended.
    fireEvent.input(editor, {
      target: {
        value: JSON.stringify({
          rules: [DAILY_CAP, { id: 'extra' }],
        }),
      },
    });
    const pending = screen.queryByText(/Применено и записано/);
    expect(pending).toBeNull();
    fireEvent.click(screen.getByText('Сохранить черновик'));
    await waitFor(() => {
      expect(seenCommands).toHaveLength(2);
    });
    expect(seenCommands[1].command_id).not.toBe(firstId);
  });

  it('retries a lost gateway with the same command id and shows no false success', async () => {
    const executed: string[] = [];
    let attempts = 0;
    const client = mockClient({
      previewCommand: async (_ctx, _csrf, command) => ({
        preview_id: 'preview-1',
        command,
        version: 3,
        challenge: 'Y2hhbGxlbmdl',
        rp_id: 'localhost',
        user_verification: 'required',
        allow_credentials: ['Y3JlZA'],
        expires_at: '2026-12-16T00:00:00Z',
        before: { generation: 3 },
        after: { generation: 4 },
        next_before: null,
      }),
      executeCommand: async (_ctx, _csrf, input) => {
        attempts += 1;
        executed.push(input.command.command_id);
        if (attempts === 1) {
          const error = new Error('Шлюз недоступен') as Error & {
            status: number;
          };
          error.status = 0;
          throw error;
        }
        return {
          command_id: input.command.command_id,
          target_id: 'policy',
          generation: 4,
          result: { published: true },
        };
      },
    });
    renderLimits(client);
    // Wait for loaded data (the live rule id), not a static heading: headings
    // render before admission resolves, the editor query must not race load.
    await waitFor(() => {
      expect(
        screen.getByRole('button', { name: 'Изменить правило daily-cap' })
      ).toBeTruthy();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Режим JSON' }));
    fireEvent.input(screen.getByLabelText('Черновик политики в JSON'), {
      target: { value: JSON.stringify({ rules: [] }) },
    });
    fireEvent.click(screen.getByText('Сохранить черновик'));
    await waitFor(() => {
      expect(screen.getByText('Предварительный эффект')).toBeTruthy();
    });
    fireEvent.click(screen.getByLabelText(/Подтверждаю именно/));
    const apply = screen.getByText('Применить с ключом');
    // The command runs only with explicit confirmation: wait until the
    // control reflects it, so apply never fires on an unconfirmed draft.
    await waitFor(() => {
      expect((apply as HTMLButtonElement).disabled).toBe(false);
    });
    fireEvent.click(apply);
    await waitFor(() => {
      expect(screen.getByText(/Шлюз недоступен/)).toBeTruthy();
    });
    // No success is shown after the failure: the receipt area stays empty.
    expect(screen.queryByText(/Применено и записано/)).toBeNull();

    fireEvent.click(screen.getByText(/Повторить безопасно/));
    await waitFor(() => {
      expect(screen.getByText(/Применено и записано/)).toBeTruthy();
    });
    expect(executed).toHaveLength(2);
    expect(executed[0]).toBe(executed[1]);
  });

  it('disables the rollback of the current version instead of refusing silently', async () => {
    const preview = vi.fn();
    const client = mockClient({
      previewCommand: preview,
    });
    renderLimits(client);
    // The rollback rows render only with loaded history: wait for the row
    // itself, not the static section heading that paints before load.
    await waitFor(() => {
      expect(screen.getByText('Откатить к 3')).toBeTruthy();
    });
    const rollbackCurrent = screen.getByText('Откатить к 3');
    expect((rollbackCurrent as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(rollbackCurrent);
    expect(preview).not.toHaveBeenCalled();
  });

  it('refuses an invalid draft without sending anything', async () => {
    const preview = vi.fn();
    const client = mockClient({
      previewCommand: preview,
    });
    renderLimits(client);
    // Wait for loaded data (the live rule id), not a static heading: headings
    // render before admission resolves, the editor query must not race load.
    await waitFor(() => {
      expect(
        screen.getByRole('button', { name: 'Изменить правило daily-cap' })
      ).toBeTruthy();
    });
    fireEvent.click(screen.getByRole('button', { name: 'Режим JSON' }));
    fireEvent.input(screen.getByLabelText('Черновик политики в JSON'), {
      target: { value: '{не json' },
    });
    const save = screen.getByText('Сохранить черновик');
    expect((save as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(save);
    expect(preview).not.toHaveBeenCalled();
    expect(screen.getByText(/Черновик — не JSON/)).toBeTruthy();
  });
});
