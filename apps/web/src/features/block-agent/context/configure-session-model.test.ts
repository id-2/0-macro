import { setInterfaceLanguage } from '@app/lib/i18n';
import type { SessionFoldSnapshot } from '@core/agent-fold/client';
import type {
  AgentSession,
  AgentSessionListener,
} from '@core/agent-session/AgentSession';
import type { SessionConfigOption } from '@service-agent-fold/generated/types';
import type { AgentAction } from '@service-agent-harness/generated/schemas';
import { ok } from 'neverthrow';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { configureSessionModel } from './configure-session-model';

// These assert the English copy.
beforeAll(() => setInterfaceLanguage('en'));

function fixture() {
  let listener: AgentSessionListener = () => {};
  const config: SessionConfigOption = {
    id: 'cursor_effort',
    name: 'Thinking',
    description: null,
    type: 'select',
    category: 'thought_level',
    currentValue: 'low',
    options: ['low', 'ultra'].map((value) => ({
      value,
      name: value,
      description: null,
      group: null,
    })),
  };
  const snapshot: SessionFoldSnapshot = {
    metadata: {
      model: 'old',
      configOptions: [config],
      notifications: [],
      reviewRevisions: [],
      noopTurn: null,
      harness: 'cursor',
      supportedModels: [],
      title: null,
      availableCommands: [],
      status: null,
      pendingInteractions: [],
      turn: 'idle',
    },
    messages: [],
  };
  const issue = vi.fn(
    async (_action: AgentAction): ReturnType<AgentSession['issue']> =>
      ok({ actionId: `action-${issue.mock.calls.length}`, status: 'sent' })
  );
  const session = {
    id: 'session',
    issue,
    snapshot: async () => snapshot,
    subscribe: (callback: AgentSessionListener) => {
      listener = callback;
      return () => {};
    },
    refresh: async () => {},
    retract: () => {},
  } satisfies Parameters<typeof configureSessionModel>[0];
  return {
    session,
    issue,
    snapshot,
    config,
    reportModel(model: string) {
      snapshot.metadata.model = model;
      listener([]);
    },
    confirm(action: number, kind: 'accepted' | 'rejected' = 'accepted') {
      const request = issue.mock.calls[action - 1]?.[0];
      if (request?.type !== 'setModel' && request?.type !== 'setConfigOption') {
        throw new Error('Expected a session setting request.');
      }
      snapshot.messages.push({
        agentSessionId: session.id,
        key: `${action}:user`,
        turn: action,
        author: { kind: 'user', userId: null },
        requestId: `action-${action}`,
        pending: false,
        parts: [
          {
            kind: 'control',
            control:
              request.type === 'setModel'
                ? { kind: 'set_model', model: request.model }
                : {
                    kind: 'set_config_option',
                    config_id: request.configId,
                    value: request.value,
                  },
            outcome:
              kind === 'accepted'
                ? { kind }
                : { kind, message: 'Model rejected' },
          },
        ],
        stop: null,
        segments: [],
        phase: null,
        postedAt: null,
      });
      listener([]);
    },
  };
}
const selection = { configId: 'cursor_effort', value: 'ultra' };
const flush = async () => {
  for (let i = 0; i < 12; i++) await Promise.resolve();
};

it('refuses a model release channel the backend cannot resolve', async () => {
  const f = fixture();
  await expect(
    configureSessionModel(f.session, 'channel:astra', selection)
  ).rejects.toThrow();
  expect(f.issue).not.toHaveBeenCalled();
});

it.each([null, 'different'])(
  'rejects an accepted model control when the runtime reports %s',
  async (reported) => {
    const f = fixture();
    const result = configureSessionModel(f.session, 'new');
    const assertion = expect(result).rejects.toThrow(
      'did not confirm the selected model'
    );
    await flush();
    f.snapshot.metadata.model = reported;
    f.confirm(1);
    await assertion;
  }
);

it('requires the model control outcome even after matching metadata arrives', async () => {
  const f = fixture();
  let finished = false;
  const result = configureSessionModel(f.session, 'new').then(() => {
    finished = true;
  });
  await flush();
  f.reportModel('new');
  await flush();
  expect(finished).toBe(false);
  f.confirm(1);
  await result;
  expect(finished).toBe(true);
});

describe('combined model and effort selection', () => {
  it('can confirm effort without changing the runtime model', async () => {
    const f = fixture();
    const result = configureSessionModel(f.session, undefined, selection);
    await flush();
    expect(f.issue.mock.calls).toEqual([
      [{ type: 'setConfigOption', ...selection }],
    ]);
    f.confirm(1);
    await result;
  });

  it('waits for the model confirmation before issuing the opaque effort, then waits for effort confirmation', async () => {
    const f = fixture();
    let finished = false;
    const result = (async () => {
      await configureSessionModel(f.session, 'new', selection);
      finished = true;
    })();
    await flush();
    expect(f.issue.mock.calls).toEqual([[{ type: 'setModel', model: 'new' }]]);
    f.snapshot.metadata.model = 'new';
    f.confirm(1);
    await flush();
    expect(f.issue.mock.calls[1]).toEqual([
      { type: 'setConfigOption', ...selection },
    ]);
    expect(finished).toBe(false);
    f.confirm(2);
    await result;
    expect(finished).toBe(true);
  });
  it('does not send effort after the model is rejected', async () => {
    const f = fixture();
    const result = configureSessionModel(f.session, 'new', selection);
    const assertion = expect(result).rejects.toThrow('Model rejected');
    await flush();
    f.confirm(1, 'rejected');
    await assertion;
    expect(f.issue).toHaveBeenCalledTimes(1);
  });
  it('revalidates discovery against the confirmed model snapshot', async () => {
    const f = fixture();
    const result = configureSessionModel(f.session, 'new', selection);
    const assertion = expect(result).rejects.toThrow('no longer supports');
    await flush();
    f.snapshot.metadata.model = 'new';
    f.snapshot.metadata.configOptions = [];
    f.confirm(1);
    await assertion;
    expect(f.issue).toHaveBeenCalledTimes(1);
  });
  it('changes only effort for the current model and skips an already selected value', async () => {
    const f = fixture();
    await configureSessionModel(f.session, 'old', {
      ...selection,
      value: 'low',
    });
    expect(f.issue).not.toHaveBeenCalled();
    const result = configureSessionModel(f.session, 'old', selection);
    await flush();
    expect(f.issue).toHaveBeenCalledWith({
      type: 'setConfigOption',
      ...selection,
    });
    f.confirm(1);
    await result;
  });
});

describe('pinning where the conversation is processed', () => {
  const processing = (values: string[]): SessionConfigOption => ({
    id: 'processing',
    name: 'Processing',
    description: null,
    type: 'select',
    category: null,
    currentValue: 'helpers',
    options: values.map((value) => ({
      value,
      name: value,
      description: null,
      group: null,
    })),
  });
  const pin = { configId: 'processing', value: 'pinned' };

  it('pins the confirmed model before the caller sends a prompt', async () => {
    const f = fixture();
    f.snapshot.metadata.configOptions.push(processing(['helpers', 'pinned']));
    const result = configureSessionModel(f.session, 'old', pin);
    await flush();
    expect(f.issue.mock.calls).toEqual([[{ type: 'setConfigOption', ...pin }]]);
    f.confirm(1);
    await result;
  });

  it('refuses to start when the model cannot be pinned', async () => {
    const f = fixture();
    f.snapshot.metadata.configOptions.push(processing(['helpers']));
    await expect(configureSessionModel(f.session, 'old', pin)).rejects.toThrow(
      'no longer supports this processing'
    );
    expect(f.issue).not.toHaveBeenCalled();
  });
});

it('confirms speed independently of reasoning effort before the caller sends a prompt', async () => {
  const f = fixture();
  f.snapshot.metadata.configOptions.push({
    ...f.config,
    id: 'speed',
    currentValue: 'standard',
    options: ['standard', 'ultrafast'].map((value) => ({
      value,
      name: value,
      description: null,
      group: null,
    })),
  });
  let finished = false;
  const result = configureSessionModel(f.session, undefined, {
    configId: 'speed',
    value: 'ultrafast',
  }).then(() => {
    finished = true;
  });
  await flush();
  expect(f.issue.mock.calls).toEqual([
    [{ type: 'setConfigOption', configId: 'speed', value: 'ultrafast' }],
  ]);
  expect(finished).toBe(false);
  f.confirm(1);
  await result;
  expect(finished).toBe(true);
});
