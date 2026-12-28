import { Language, setInterfaceLanguage } from '@app/lib/i18n';
import type { InputAttachmentData } from '@channel/Input/types';
import { Model } from '@core/component/AI/constant/model';
import {
  preferredSpeed,
  setPreferredSpeed,
} from '@core/component/AI/signal/speed';
import { toast } from '@core/component/Toast/Toast';
import type { TurnState } from '@service-agent-fold/generated/types';
import type { DiscoverAgentCapabilitiesRequest } from '@service-agent-harness/generated/schemas';
import { cleanup, fireEvent, render, screen } from '@solidjs/testing-library';
import { createSignal, mergeProps } from 'solid-js';
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  onTestFinished,
  vi,
} from 'vitest';
import type { UnifiedModelSelectorState } from '../../agents-view/components/unified-model-selector/root';
import { compileRequestOptions } from '../../request-builder/request-options';
import type { SelectSessionConfigOption } from '../state/session-config';
import type { ProcessingPlacementProps } from '../ui/ProcessingPlacement';
import type { AgentInputProps } from '../ui/agent-input-props';
import type { QueuedPromptsProps } from '../ui/QueuedPrompts';
import { AgentComposer } from './AgentComposer';

const speedOption = (values: string[]) => ({
  id: 'speed',
  name: 'Priority tier',
  category: null,
  description: null,
  type: 'select',
  currentValue: values[0],
  options: values.map((value) => ({
    value,
    name: value,
    group: null,
    description: null,
  })),
});

const mocks = vi.hoisted(() => ({
  session: (): { canEdit?: boolean; harness?: string; ownerId?: string } => ({
    canEdit: false,
  }),
  personalBot: false,
  ownerOnly: false,
  turn: () => 'idle' as TurnState,
  issue: vi.fn(),
  selectModel: vi.fn(),
  steer: vi.fn(),
  editQueued: vi.fn(),
  removeQueued: vi.fn(),
  steerQueued: vi.fn(),
  upload: vi.fn(),
  consumeNotes: vi.fn(),
  metadata: () =>
    undefined as { model: string; configOptions: unknown[] } | undefined,
  input: undefined as AgentInputProps | undefined,
  model: undefined as UnifiedModelSelectorState | undefined,
  realSelector: false,
  capabilityTarget: undefined as
    | (() => DiscoverAgentCapabilitiesRequest | undefined)
    | undefined,
  capabilities: () => ({ configOptions: [] as SelectSessionConfigOption[] }),
  queued: undefined as QueuedPromptsProps | undefined,
  placement: undefined as ProcessingPlacementProps | undefined,
  queueEntries: (): { actionId: string; kind: string; prompt?: string }[] => [
    { actionId: 'queued-1', kind: 'prompt', prompt: 'Queued request' },
  ],
}));

vi.mock('@app/features/changes/context/changes-controller', () => ({
  useOptionalChanges: () => ({ consumeSendableNotes: mocks.consumeNotes }),
}));
vi.mock('@channel/Input', () => ({
  createInputAttachmentTracker: () => ({
    attachments: () => [],
    clearAttachments: vi.fn(),
    removeAttachment: vi.fn(),
  }),
  uploadInputAttachments: mocks.upload,
}));
vi.mock('@core/component/Toast/Toast', () => ({ toast: { failure: vi.fn() } }));
vi.mock('@core/util/upload', () => ({ uploadFile: vi.fn() }));
vi.mock('@queries/agents/capabilities', () => ({
  useAgentCapabilitiesQuery: (
    target: () => DiscoverAgentCapabilitiesRequest | undefined
  ) => {
    mocks.capabilityTarget = target;
    return {
      get isSuccess() {
        return target() !== undefined;
      },
      get data() {
        return mocks.capabilities();
      },
    };
  },
}));
vi.mock('../context/AgentSessionContext', () => ({
  useAgentSession: () => ({
    session: () => mocks.session(),
    personalBot: () => mocks.personalBot,
    ownerOnly: () => mocks.ownerOnly,
    displayName: (id: string) => id,
    userId: () => 'viewer',
    interactions: { pending: () => [], canAnswer: () => false },
    toolApprovals: { pending: () => [] },
    subagents: { runs: () => [], runningRuns: () => [] },
    issue: mocks.issue,
    selectModel: mocks.selectModel,
    loadFailed: () => false,
    messages: () => [],
    metadata: () => mocks.metadata(),
    pending: () => false,
    initialInput: 'Document context',
    queue: {
      entries: () => mocks.queueEntries(),
      edit: mocks.editQueued,
      remove: mocks.removeQueued,
      steer: mocks.steerQueued,
    },
    steer: mocks.steer,
    steerFailed: () => new Set(),
    turn: () => mocks.turn(),
    sessionId: () => 'session-1',
    registerQuoteInsert: vi.fn(),
  }),
}));
vi.mock('@app/features/agents-view/components/ChatComposer', () => ({
  ChatSessionInput: (props: AgentInputProps) => {
    mocks.input = props;
    return <div>{props.modelControl}</div>;
  },
}));
vi.mock('../ui', () => ({
  QueuedPrompts: (props: QueuedPromptsProps) => {
    mocks.queued = props;
    return null;
  },
  ComposerNotice: () => null,
  ProcessingPlacement: (props: ProcessingPlacementProps) => {
    mocks.placement = props;
    return null;
  },
}));
vi.mock('@app/features/agents-view/model-selector', async (importOriginal) => {
  const actual =
    await importOriginal<
      typeof import('@app/features/agents-view/model-selector')
    >();
  return {
    UnifiedModelSelector: (props: { state: UnifiedModelSelectorState }) => {
      mocks.model = mergeProps(() => props.state);
      return mocks.realSelector ? (
        <actual.UnifiedModelSelector {...props} />
      ) : null;
    },
  };
});
vi.mock('@core/context/user', () => ({ useUserId: () => () => 'viewer' }));
vi.mock('./PermissionRequest', () => ({ PermissionRequest: () => null }));
// AI usage reads the billing summary; it has its own browser coverage.
vi.mock('@app/features/usage/chat-usage', () => ({
  createChatUsage: () => ({
    meter: () => null,
    notice: () => null,
    open: () => false,
  }),
}));

beforeEach(() => {
  localStorage.clear();
  setInterfaceLanguage(Language.en);
  vi.resetAllMocks();
  mocks.turn = () => 'idle';
  mocks.metadata = () => undefined;
  mocks.realSelector = false;
  mocks.model = undefined;
  mocks.capabilityTarget = undefined;
  mocks.capabilities = () => ({ configOptions: [] });
  mocks.session = () => ({ canEdit: false });
  mocks.personalBot = false;
  mocks.ownerOnly = false;
  mocks.input = undefined;
  mocks.placement = undefined;
  mocks.queueEntries = () => [
    { actionId: 'queued-1', kind: 'prompt', prompt: 'Queued request' },
  ];
  mocks.issue.mockResolvedValue({ isErr: () => false });
  setPreferredSpeed('priority');
});
afterEach(cleanup);

it('passes opening context to the composer without issuing it', () => {
  render(() => <AgentComposer />);
  expect(mocks.input?.initialInput).toBe('Document context');
  expect(mocks.issue).not.toHaveBeenCalled();
});

it('opens Auto directly from the session composer', async () => {
  mocks.realSelector = true;
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  mocks.metadata = () => ({ model: 'auto', configOptions: [] });
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    }
  );
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
  render(() => <AgentComposer />);
  fireEvent.click(
    screen.getByRole('button', { name: 'Choose an agent or model' })
  );
  expect(
    await screen.findByRole('textbox', { name: 'Search agents and models' })
  ).toBeTruthy();
  expect(mocks.model?.model).toBe('auto');
});

it('keeps the advertised default separate from confirmed session effort and scopes it to the model', () => {
  const effort: SelectSessionConfigOption = {
    id: 'opaque-effort',
    name: 'Thinking',
    description: null,
    category: 'thought_level',
    type: 'select',
    currentValue: 'high',
    options: [
      { value: 'low', name: 'Low', description: null, group: null },
      { value: 'high', name: 'High', description: null, group: null },
    ],
  };
  const [model, setModel] = createSignal('gpt-6.1-sol');
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  mocks.metadata = () => ({ model: model(), configOptions: [effort] });
  mocks.capabilities = () => ({
    configOptions: [{ ...effort, currentValue: 'low' }],
  });
  render(() => <AgentComposer />);
  expect(mocks.model?.effort?.currentValue).toBe('high');
  expect(mocks.model?.defaultEffortValue).toBe('low');
  expect(mocks.capabilityTarget?.()).toEqual({
    harness: 'in-memory',
    model: 'gpt-6.1-sol',
  });
  setModel('gpt-6-astra');
  expect(mocks.capabilityTarget?.()?.model).toBe('gpt-6-astra');
  mocks.session = () => ({ canEdit: true, harness: 'macrod' });
  expect(mocks.capabilityTarget?.()).toBeUndefined();
});
describe('view-only session controls', () => {
  it('disables and guards prompt, model, stop, queue, and attachment actions', async () => {
    render(() => <AgentComposer />);

    expect(mocks.input?.disabled).toBe(true);
    expect(mocks.input?.readOnly).toBe(true);
    expect(mocks.input?.placeholder).toBe(
      'You have view-only access to this agent session'
    );
    expect(mocks.model?.disabled).toBe(true);
    expect(mocks.queued?.disabled).toBe(true);

    await mocks.input?.onSend('A new prompt', []);
    mocks.input?.onStop?.();
    mocks.input?.onAttachFiles?.([new File(['text'], 'note.txt')]);
    await mocks.model?.onModel('new-model');
    // Read-only: the edit is not sent, so nothing is there to await.
    expect(mocks.queued?.onEdit('queued-1', 'Edited prompt')).toBeUndefined();
    mocks.queued?.onRemove('queued-1');

    expect(mocks.issue).not.toHaveBeenCalled();
    expect(mocks.selectModel).not.toHaveBeenCalled();
    expect(mocks.upload).not.toHaveBeenCalled();
    expect(mocks.consumeNotes).not.toHaveBeenCalled();
    mocks.queued?.onSteer?.('queued-1');
    expect(mocks.editQueued).not.toHaveBeenCalled();
    expect(mocks.removeQueued).not.toHaveBeenCalled();
    expect(mocks.steer).not.toHaveBeenCalled();
    expect(mocks.queued?.onSteer).toBeUndefined();
  });

  it('steers one queued message while a turn is in flight', () => {
    mocks.session = () => ({ canEdit: true });
    mocks.turn = () => 'running';
    render(() => <AgentComposer />);

    expect(mocks.queued?.onSteer).toEqual(expect.any(Function));
    mocks.queued?.onSteer?.('queued-1');
    expect(mocks.steer).toHaveBeenCalledWith('queued-1');
  });

  it('reacts to a permission downgrade without remounting', async () => {
    const [canEdit, setCanEdit] = createSignal(true);
    mocks.session = () => ({ canEdit: canEdit() });
    render(() => <AgentComposer />);
    expect(mocks.input?.disabled).toBe(false);
    expect(mocks.model?.disabled).toBe(false);

    setCanEdit(false);

    expect(mocks.input?.readOnly).toBe(true);
    expect(mocks.model?.disabled).toBe(true);
    expect(mocks.queued?.disabled).toBe(true);
    await mocks.input?.onSend('Cannot send now', []);
    expect(mocks.issue).not.toHaveBeenCalled();
    expect(mocks.selectModel).not.toHaveBeenCalled();
  });

  it.each([true, undefined])(
    'preserves editable drafts before a read-only result (%s)',
    async (canEdit) => {
      mocks.session = () => ({ canEdit });
      render(() => <AgentComposer />);

      expect(mocks.input?.disabled).toBe(false);
      expect(mocks.input?.readOnly).toBe(false);
      expect(mocks.queued?.disabled).toBe(false);
      await mocks.input?.onSend('A permitted prompt', []);
      expect(mocks.issue).toHaveBeenCalledWith({
        type: 'prompt',
        prompt: 'A permitted prompt',
      });
    }
  );
});

describe('a session of somebody else’s personal bot', () => {
  beforeEach(() => {
    mocks.session = () => ({ canEdit: true, ownerId: 'Ada' });
    mocks.personalBot = true;
    mocks.ownerOnly = true;
  });

  it('says who may write instead of offering a message field', () => {
    render(() => <AgentComposer />);

    expect(mocks.input).toBeUndefined();
    expect(screen.getByText(/^Only Ada can write to this bot/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Stop' })).toBeNull();
    expect(mocks.queued?.disabled).toBe(true);
    mocks.queued?.onRemove('queued-1');
    expect(mocks.removeQueued).not.toHaveBeenCalled();
  });

  it('lets the viewer stop the bot while it works, and nothing else', () => {
    mocks.turn = () => 'running';
    render(() => <AgentComposer />);

    expect(mocks.queued?.onSteer).toBeUndefined();
    fireEvent.click(screen.getByRole('button', { name: 'Stop' }));
    expect(mocks.issue.mock.calls).toEqual([[{ type: 'stop' }]]);
  });
});

describe('Enter on an empty composer', () => {
  it('steers the top rendered queued row once: the newest, not the next to send', () => {
    mocks.session = () => ({ canEdit: true });
    mocks.turn = () => 'running';
    mocks.queueEntries = () => [
      { actionId: 'oldest', kind: 'prompt', prompt: 'Next to send' },
      { actionId: 'newest', kind: 'prompt', prompt: 'Just queued' },
    ];
    render(() => <AgentComposer />);

    mocks.input?.onEnterEmpty?.();
    expect(mocks.steer).toHaveBeenCalledOnce();
    expect(mocks.steer).toHaveBeenCalledWith('newest');
    expect(mocks.issue).not.toHaveBeenCalled();
  });

  it('steers a queued compact at the top like its Steer button', () => {
    mocks.session = () => ({ canEdit: true });
    mocks.turn = () => 'stopping';
    mocks.queueEntries = () => [
      { actionId: 'prompt-1', kind: 'prompt', prompt: 'Queued request' },
      { actionId: 'compact-1', kind: 'compact' },
    ];
    render(() => <AgentComposer />);

    mocks.input?.onEnterEmpty?.();
    expect(mocks.steer).toHaveBeenCalledWith('compact-1');
  });

  it('does nothing without a queue, a turn to steer, or edit access', () => {
    mocks.session = () => ({ canEdit: true });
    mocks.turn = () => 'running';
    mocks.queueEntries = () => [];
    const { unmount } = render(() => <AgentComposer />);
    expect(mocks.input?.onEnterEmpty).toBeUndefined();
    unmount();

    mocks.queueEntries = () => [
      { actionId: 'queued-1', kind: 'prompt', prompt: 'Queued request' },
    ];
    mocks.turn = () => 'idle';
    const idle = render(() => <AgentComposer />);
    expect(mocks.input?.onEnterEmpty).toBeUndefined();
    idle.unmount();

    mocks.turn = () => 'running';
    mocks.session = () => ({ canEdit: false });
    render(() => <AgentComposer />);
    expect(mocks.input?.onEnterEmpty).toBeUndefined();
    expect(mocks.steer).not.toHaveBeenCalled();
  });
});

it('keeps steering queued messages while the turn transitions', () => {
  const [turn, setTurn] = createSignal<TurnState>('running');
  mocks.turn = turn;
  mocks.session = () => ({ canEdit: true });
  render(() => <AgentComposer />);
  expect(mocks.queued?.onSteer).toEqual(expect.any(Function));
  for (const next of ['stopping', 'starting'] as const) {
    setTurn(next);
    expect(mocks.queued?.onSteer).toEqual(expect.any(Function));
  }
});

it('resets speed only after a confirmed in-memory model pick', async () => {
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  mocks.selectModel.mockResolvedValue(undefined);
  render(() => <AgentComposer />);
  expect(await mocks.model?.onModel('new-model')).toBe(true);
  expect(preferredSpeed()).toBe('standard');
  setPreferredSpeed('priority');
  mocks.session = () => ({ canEdit: true, harness: 'cursor' });
  expect(await mocks.model?.onModel('cursor-model')).toBe(true);
  expect(preferredSpeed()).toBe('priority');
});

it('preserves later speed picks across an asynchronous model change', async () => {
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  let finish!: () => void;
  mocks.selectModel.mockImplementation(
    () =>
      new Promise<void>((resolve) => {
        finish = resolve;
      })
  );
  render(() => <AgentComposer />);
  const change = mocks.model?.onModel('new-model');
  expect(preferredSpeed()).toBe('priority');
  setPreferredSpeed('ultrafast');
  setPreferredSpeed('priority');
  finish();
  expect(await change).toBe(true);
  expect(preferredSpeed()).toBe('priority');
});

it('does not reset speed after a rejected model pick', async () => {
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  mocks.selectModel.mockRejectedValue(new Error('Unavailable'));
  render(() => <AgentComposer />);
  expect(await mocks.model?.onModel('new-model')).toBe(false);
  expect(preferredSpeed()).toBe('priority');
});

it('retains an unsent draft when speed configuration is rejected', async () => {
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  mocks.metadata = () => ({
    model: 'openai/gpt-6-astra',
    configOptions: [speedOption(['standard', 'priority', 'ultrafast'])],
  });
  mocks.selectModel.mockRejectedValue(new Error('Unavailable'));
  render(() => <AgentComposer />);
  mocks.input?.onDraftChange?.('Keep this draft');
  mocks.input?.onDraftChange?.('');
  await mocks.input?.onSend('Keep this draft', []);
  await vi.waitFor(() => expect(mocks.input?.draft).toBe('Keep this draft'));
  expect(mocks.issue).not.toHaveBeenCalled();
  expect(mocks.consumeNotes).not.toHaveBeenCalled();
});

it('skips the tier round trip when the session already runs the preferred tier', async () => {
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  setPreferredSpeed('standard');
  mocks.metadata = () => ({
    model: 'openai/gpt-6-astra',
    configOptions: [speedOption(['standard', 'priority'])],
  });
  render(() => <AgentComposer />);
  await mocks.input?.onSend('Standard is current', []);
  expect(mocks.selectModel).not.toHaveBeenCalled();
});

it('has no model control for a personal bot and sends without one', async () => {
  mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
  mocks.metadata = () => ({
    model: 'openai/gpt-6-astra',
    configOptions: [speedOption(['standard', 'priority'])],
  });
  mocks.personalBot = true;
  render(() => <AgentComposer />);
  await mocks.input?.onSend('Hello', []);

  expect(mocks.model).toBeUndefined();
  expect(mocks.input?.modelName).toBeUndefined();
  // The preferred speed is another tier: applying it would choose for the bot.
  expect(mocks.selectModel).not.toHaveBeenCalled();
  expect(mocks.issue).toHaveBeenCalledWith({ type: 'prompt', prompt: 'Hello' });
});

it.each([
  ['macrod', ['standard', 'priority', 'fast']],
  ['in-memory', ['default', 'turbo']],
])('leaves %s speed values %j alone', async (harness, values) => {
  mocks.session = () => ({ canEdit: true, harness });
  mocks.metadata = () => ({
    model: 'external/model',
    configOptions: [speedOption(values)],
  });
  render(() => <AgentComposer />);
  await mocks.input?.onSend('Use external settings', []);
  expect(mocks.selectModel).not.toHaveBeenCalled();
  expect(mocks.issue).toHaveBeenCalledWith({
    type: 'prompt',
    prompt: 'Use external settings',
  });
});

it('retains the draft if editing access is revoked while applying speed', async () => {
  const [canEdit, setCanEdit] = createSignal(true);
  mocks.session = () => ({ canEdit: canEdit(), harness: 'in-memory' });
  mocks.metadata = () => ({
    model: 'openai/gpt-6-astra',
    configOptions: [speedOption(['standard', 'priority', 'ultrafast'])],
  });
  let finish!: () => void;
  mocks.selectModel.mockImplementation(
    () =>
      new Promise<void>((resolve) => {
        finish = resolve;
      })
  );
  render(() => <AgentComposer />);
  const sent = mocks.input?.onSend('Keep after permission change', []);
  expect(mocks.selectModel).toHaveBeenCalledWith('openai/gpt-6-astra', {
    configId: 'speed',
    value: 'priority',
  });
  setCanEdit(false);
  finish();
  await sent;
  await vi.waitFor(() =>
    expect(mocks.input?.draft).toBe('Keep after permission change')
  );
  expect(mocks.issue).not.toHaveBeenCalled();
  expect(mocks.consumeNotes).not.toHaveBeenCalled();
});

describe('a message that fails to send', () => {
  const file: InputAttachmentData = {
    id: 'file-1',
    name: 'notes.txt',
    kind: 'document',
  };

  it.each([
    [
      'refused',
      () => mocks.issue.mockResolvedValue({ isErr: () => true, error: [] }),
    ],
    ['thrown', () => mocks.issue.mockRejectedValue(new Error('offline'))],
  ])('comes back with its file when %s', async (_, fail) => {
    mocks.session = () => ({ canEdit: true });
    fail();
    render(() => <AgentComposer />);
    mocks.input?.onDraftChange?.('');
    await expect(mocks.input?.onSend('Lost?', [file])).resolves.toBe(false);
    expect(mocks.input?.draft).toBe('Lost?');
    expect(mocks.input?.attachments?.map((a) => a.id)).toEqual(['file-1']);
  });

  it('keeps text typed after sending', async () => {
    mocks.session = () => ({ canEdit: true });
    let refuse!: () => void;
    mocks.issue.mockReturnValue(
      new Promise((resolve) => {
        refuse = () => resolve({ isErr: () => true, error: [] });
      })
    );
    render(() => <AgentComposer />);
    mocks.input?.onDraftChange?.('');
    const sent = mocks.input?.onSend('First', []);
    mocks.input?.onDraftChange?.('Typed meanwhile');
    refuse();
    await sent;
    expect(mocks.input?.draft).toBe('Typed meanwhile\n\nFirst');
  });

  it('comes back with the review notes it carried', async () => {
    mocks.session = () => ({ canEdit: true });
    mocks.consumeNotes.mockReturnValue('Review notes');
    mocks.issue.mockResolvedValue({ isErr: () => true, error: [] });
    render(() => <AgentComposer />);
    mocks.input?.onDraftChange?.('');
    await mocks.input?.onSend('Lost?', []);
    expect(mocks.input?.draft).toBe('Lost?\n\nReview notes');
  });

  it('is left to the transcript when the agent may not run', async () => {
    mocks.session = () => ({ canEdit: true });
    mocks.issue.mockResolvedValue({
      isErr: () => true,
      error: [{ code: 'NO_RUNTIME_ACCESS', message: 'stopped' }],
    });
    render(() => <AgentComposer />);
    mocks.input?.onDraftChange?.('');
    await mocks.input?.onSend('Stopped', [file]);
    expect(mocks.input?.draft).toBe('');
    expect(mocks.input?.attachments).toEqual([]);
    expect(toast.failure).not.toHaveBeenCalled();
  });

  it('restores nothing when the send succeeds', async () => {
    mocks.session = () => ({ canEdit: true });
    render(() => <AgentComposer />);
    mocks.input?.onDraftChange?.('');
    await expect(mocks.input?.onSend('Sent', [file])).resolves.toBe(true);
    expect(mocks.input?.draft).toBe('');
    expect(mocks.input?.attachments).toEqual([]);
  });
});

it('allows another prompt after a failed turn', async () => {
  mocks.session = () => ({ canEdit: true });
  mocks.turn = () => 'failed';
  render(() => <AgentComposer />);

  expect(mocks.input?.busy).toBe(false);
  await mocks.input?.onSend('Try again', []);
  expect(mocks.issue).toHaveBeenCalledWith({
    type: 'prompt',
    prompt: 'Try again',
  });
});

it.each([
  ['in-memory', Model.gpt62Sol],
  ['macrod', 'openai/gpt-5.6'],
])(
  "shows a %s session's last model %s until its next turn",
  (harness, shown) => {
    mocks.session = () => ({ canEdit: true, harness });
    mocks.metadata = () => ({ model: 'openai/gpt-5.6', configOptions: [] });
    render(() => <AgentComposer />);
    expect(mocks.model?.model).toBe(shown);
    expect(mocks.selectModel).not.toHaveBeenCalled();
  }
);

describe('a message configured in the Options panel', () => {
  it('queues behind a running turn with its options and leaves the session model alone', async () => {
    mocks.session = () => ({ canEdit: true });
    mocks.turn = () => 'running';
    const request = compileRequestOptions(
      {
        instructions: 'Cite sources',
        format: 'table',
        keep: false,
        template: null,
      },
      {
        prompt: 'Compare plans',
        attachments: [],
        highEffort: true,
        language: 'en',
      }
    );
    render(() => <AgentComposer />);
    expect(mocks.input?.busy).toBe(true);
    await expect(
      mocks.input?.onSend(
        request.prompt,
        request.attachments,
        request.turnOptions
      )
    ).resolves.toBe(true);
    expect(mocks.issue).toHaveBeenCalledWith({
      type: 'prompt',
      prompt:
        'Compare plans\n\nAdditional instructions:\nCite sources\n\nAnswer format: a Markdown table.',
      turnOptions: { reasoningEffort: 'high' },
    });
    expect(mocks.selectModel).not.toHaveBeenCalled();
  });

  it('rides only its own message, and leaves with it when withdrawn', async () => {
    mocks.session = () => ({ canEdit: true });
    mocks.turn = () => 'running';
    mocks.removeQueued.mockResolvedValue(undefined);
    render(() => <AgentComposer />);
    await mocks.input?.onSend('Think this through', [], {
      reasoningEffort: 'high',
    });
    await mocks.input?.onSend('Then summarize', []);
    expect(mocks.issue.mock.calls).toEqual([
      [
        {
          type: 'prompt',
          prompt: 'Think this through',
          turnOptions: { reasoningEffort: 'high' },
        },
      ],
      [{ type: 'prompt', prompt: 'Then summarize' }],
    ]);
    // Withdrawing a waiting message is one removal by its id: nothing is
    // resent, and no session setting changes.
    mocks.queued?.onRemove('queued-1');
    expect(mocks.removeQueued).toHaveBeenCalledExactlyOnceWith('queued-1');
    expect(mocks.issue).toHaveBeenCalledTimes(2);
    expect(mocks.selectModel).not.toHaveBeenCalled();
  });

  it('hands the agent editor link to the composer', () => {
    const openSettings = vi.fn();
    render(() => <AgentComposer onOpenAgentSettings={openSettings} />);
    mocks.input?.onOpenAgentSettings?.();
    expect(openSettings).toHaveBeenCalledOnce();
  });
});

describe('where the conversation is processed', () => {
  const processingOption = (currentValue: string) => ({
    id: 'processing',
    name: 'Processing',
    category: null,
    description: `Runs in Rox cloud on Kimi K3 (${currentValue}).`,
    type: 'select',
    currentValue,
    options: ['helpers', 'pinned'].map((value) => ({
      value,
      name: value,
      group: null,
      description: null,
    })),
  });

  it('shows the placement and pins once the runtime confirms it', async () => {
    mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
    mocks.metadata = () => ({
      model: 'fireworks/kimi-k3',
      configOptions: [processingOption('helpers')],
    });
    render(() => <AgentComposer />);
    expect(mocks.placement?.description).toBe(
      'Runs in Rox cloud on Kimi K3 (helpers).'
    );
    expect(mocks.placement?.pinned).toBe(false);
    mocks.selectModel.mockResolvedValue(undefined);
    mocks.placement?.onToggle();
    await vi.waitFor(() =>
      expect(mocks.selectModel).toHaveBeenCalledExactlyOnceWith(
        'fireworks/kimi-k3',
        { configId: 'processing', value: 'pinned' }
      )
    );
  });

  it('keeps a pinned session on its model', async () => {
    mocks.session = () => ({ canEdit: true, harness: 'in-memory' });
    mocks.metadata = () => ({
      model: 'fireworks/kimi-k3',
      configOptions: [processingOption('pinned')],
    });
    render(() => <AgentComposer />);
    expect(mocks.placement?.pinned).toBe(true);
    expect(await mocks.model?.onModel('openai/gpt-5.6')).toBe(false);
    expect(mocks.selectModel).not.toHaveBeenCalled();
    expect(toast.failure).toHaveBeenCalledOnce();
  });

  it('shows nothing for a runtime that does not report processing', () => {
    mocks.session = () => ({ canEdit: true, harness: 'cursor' });
    mocks.metadata = () => ({ model: 'cursor-model', configOptions: [] });
    render(() => <AgentComposer />);
    expect(mocks.placement).toBeUndefined();
  });
});
