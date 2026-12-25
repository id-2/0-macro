/**
 * Test packages. `test.control` declares one contribution of each kind in
 * `CONTRIBUTION_KINDS`; `test.throwing` fails in `activate`. Neither
 * is one of the shipped packages, and no host file names them.
 */

import type {
  ChatCardProps,
  ComposerSourceRequest,
  ComposerSourceRow,
  TaskRun,
} from '@rox-one/extension-sdk';
import { createSignal, onCleanup } from 'solid-js';
import { vi } from 'vitest';
import type {
  CommandRow,
  EffectiveSetState,
  NotificationFeed,
  SessionUpdateFeed,
} from '../context/contracts';
import type {
  EffectiveSet,
  EnabledPackage,
  ExtensionEntry,
  ExtensionModule,
  HostManifest,
} from '../core/types';

export const CONTROL_ID = 'test.control';
export const THROWING_ID = 'test.throwing';

export const CONTROL_MANIFEST: HostManifest = {
  manifestVersion: '0.2',
  id: CONTROL_ID,
  publisher: { id: 'test', name: 'Test' },
  version: '1.0.0',
  display: {
    nameKey: 'name',
    summaryKey: 'summary',
    descriptionKey: 'description',
  },
  compatibility: {
    rox: { min: '2026.1.0.0', below: '2027.1.0.0' },
    sdk: { min: '0.1.0', below: '0.2.0' },
  },
  platforms: ['web', 'desktop', 'ios', 'android'],
  locales: { namespace: 'extTestControl', supported: ['en', 'ru'] },
  permissions: [
    { capability: 'tasks.read', reasonKey: 'tasksReason' },
    {
      capability: 'tasks.write',
      reasonKey: 'tasksWriteReason',
      optional: true,
    },
    {
      capability: 'sessions.read',
      reasonKey: 'sessionsReadReason',
      optional: true,
    },
    {
      capability: 'sessions.write',
      reasonKey: 'sessionsWriteReason',
      optional: true,
    },
    {
      capability: 'documents.read',
      reasonKey: 'documentsReadReason',
      optional: true,
    },
    {
      capability: 'documents.write',
      reasonKey: 'documentsWriteReason',
      optional: true,
    },
  ],
  settings: [
    {
      type: 'string',
      key: 'note',
      labelKey: 'settingNote',
      maxLength: 200,
      default: 'initial',
    },
  ],
  license: 'MIT',
  source: { kind: 'original' },
  contributions: [
    {
      kind: 'panel',
      id: 'control-panel',
      titleKey: 'panelTitle',
      placement: 'side-panel',
      objectTypes: ['document'],
      handler: 'controlPanel',
    },
    {
      kind: 'objectAction',
      id: 'control-action',
      titleKey: 'actionTitle',
      objectTypes: ['document', 'task'],
      selection: 'multiple',
      handler: 'controlAction',
    },
    {
      kind: 'command',
      id: 'control-command',
      titleKey: 'commandTitle',
      handler: 'controlCommand',
    },
    {
      kind: 'settingsPage',
      id: 'control-settings',
      titleKey: 'settingsTitle',
      handler: 'controlSettings',
    },
    {
      kind: 'chatCard',
      id: 'control-card',
      tool: 'control-tool',
      render: 'component',
      handler: 'controlCard',
    },
    {
      kind: 'eventHandler',
      id: 'control-events',
      events: ['notification.received', 'session.updated'],
      runsOn: 'web',
      handler: 'onNotification',
    },
    {
      kind: 'agentTool',
      id: 'control-tool',
      titleKey: 'toolTitle',
      description: 'Returns the control value.',
      hint: 'readonly',
      inputSchema: { type: 'object', properties: {} },
      requires: ['tasks.read'],
      handler: 'controlTool',
    },
    {
      kind: 'backgroundTask',
      id: 'control-task',
      runsOn: 'web',
      requires: ['tasks.read'],
      handler: 'controlTask',
    },
    {
      kind: 'executorAdapter',
      id: 'control-adapter',
      titleKey: 'adapterTitle',
      scheme: 'control',
      handler: 'controlAdapter',
    },
    {
      kind: 'beforeToolCallAdvisor',
      id: 'control-advisor',
      titleKey: 'advisorTitle',
      handler: 'controlAdvisor',
    },
    {
      kind: 'styleSlot',
      id: 'control-style',
      titleKey: 'styleTitle',
      slot: 'chat-surface',
      allowedTokens: ['--rox-chat-bg'],
      tokens: { '--rox-chat-bg': 'transparent' },
    },
    {
      kind: 'sidebarGroup',
      id: 'control-sidebar-group',
      titleKey: 'sidebarGroupTitle',
      target: 'conversations',
      handler: 'controlSidebarGroup',
    },
    {
      kind: 'slot',
      id: 'control-task-card',
      titleKey: 'taskCardTitle',
      slot: 'task-card',
      mode: 'exclusive',
      handler: 'controlTaskCard',
    },
    {
      kind: 'contentTransform',
      id: 'control-transform',
      titleKey: 'transformTitle',
      target: 'task-list',
      ops: [
        { op: 'hideWhere', when: { field: 'status', values: ['done'] } },
        {
          op: 'badgeWhere',
          when: { field: 'priority', values: ['high'] },
          labelKey: 'hotBadge',
        },
      ],
    },
    {
      kind: 'composerSource',
      id: 'control-plus',
      titleKey: 'plusTitle',
      role: 'plus',
      handler: 'controlPlus',
    },
    {
      kind: 'documentProvider',
      id: 'control-documents',
      titleKey: 'documentsTitle',
      formats: [{ fileType: 'od-design', version: 1 }],
      capabilities: ['preview', 'edit'],
      handler: 'controlDocument',
    },
    {
      kind: 'agentSkill',
      id: 'control-skill',
      titleKey: 'skillTitle',
      name: 'Control',
      description: 'Report the control value.',
      markdown: '# Control',
    },
    {
      kind: 'agentInstructions',
      id: 'control-instructions',
      titleKey: 'instructionsTitle',
      text: 'Answer in short sentences.',
    },
    {
      kind: 'mcpServer',
      id: 'control-mcp',
      titleKey: 'mcpTitle',
      url: 'https://mcp.example.com/sse',
      connection: 'control-mcp',
    },
    {
      kind: 'theme',
      id: 'control-theme',
      labelKey: 'themeLabel',
      appearance: 'dark',
      tokens: {
        '--bg-canvas': '#111111',
        '--text-primary': '#f5f5f5',
      },
    },
  ],
};

export const THROWING_MANIFEST: HostManifest = {
  ...CONTROL_MANIFEST,
  id: THROWING_ID,
  locales: { namespace: 'extTestThrowing', supported: ['en', 'ru'] },
  permissions: [],
  contributions: [
    {
      kind: 'command',
      id: 'throwing-command',
      titleKey: 'commandTitle',
      handler: 'throwingCommand',
    },
  ],
};

/** Spies shared by the control module, reset per test. */
export function createControlSpies() {
  return {
    activate: vi.fn(),
    deactivate: vi.fn(),
    command: vi.fn(),
    action: vi.fn(),
    notification: vi.fn(),
    renderPanel: vi.fn(),
    task: vi.fn(),
  };
}

export type ControlSpies = ReturnType<typeof createControlSpies>;

export function controlModule(spies: ControlSpies): ExtensionModule {
  return {
    activate: spies.activate,
    deactivate: spies.deactivate,
    handlers: {
      controlPanel: () => {
        spies.renderPanel();
        return <p data-testid="control-panel">control panel</p>;
      },
      controlAction: spies.action,
      controlCommand: spies.command,
      controlSettings: () => <p data-testid="control-settings">settings</p>,
      // With `{ task: true }` as its result, the card starts `control-task`
      // under its taskKey and shows the run's result once it is done.
      controlCard: (props: ChatCardProps) => {
        const tasks = props.host.tasks;
        const asked = (props.result as { task?: boolean } | undefined)?.task;
        const [run, setRun] = createSignal<TaskRun | undefined>();
        if (tasks && asked && props.taskKey) {
          onCleanup(tasks.watch(props.taskKey, setRun));
          setRun(tasks.start('control-task', props.taskKey, props.result));
        }
        return (
          <p data-testid="control-card">
            {(() => {
              const state = run()?.state;
              return state?.status === 'done' ? String(state.result) : 'card';
            })()}
          </p>
        );
      },
      onNotification: (_host: unknown, event: unknown) =>
        spies.notification(event),
      controlTaskCard: () => <p data-testid="control-task-card">card</p>,
      controlTask: (host: unknown, run: unknown) => spies.task(host, run),
      controlDocument: (props: { mode: string }) => (
        <p data-testid="control-document">{props.mode}</p>
      ),
      // `bad` lacks a label on purpose: the host must drop it.
      controlPlus: (_host: unknown, request: ComposerSourceRequest) =>
        [
          { id: 'note', label: `Note ${request.query}`.trim() },
          { id: 'bad' },
          {
            id: 'spec',
            label: 'Spec',
            insert: { kind: 'link', href: 'https://example.com/spec' },
          },
        ] as unknown as ComposerSourceRow[],
      controlSidebarGroup: (
        _host: unknown,
        context: { items: readonly { id: string }[] }
      ) => ({
        groups: [
          {
            id: 'control-group',
            label: 'Control',
            itemIds: context.items.map((item) => item.id),
          },
        ],
      }),
    },
  };
}

export const THROWING_MODULE: ExtensionModule = {
  activate: () => {
    throw new Error('activate failed on purpose');
  },
  handlers: { throwingCommand: () => {} },
};

export function controlEntries(spies: ControlSpies) {
  const loadControl = vi.fn(async () => ({ default: controlModule(spies) }));
  const loadThrowing = vi.fn(async () => ({ default: THROWING_MODULE }));
  const entries: ExtensionEntry[] = [
    { id: CONTROL_ID, version: '1.0.0', load: loadControl },
    { id: THROWING_ID, version: '1.0.0', load: loadThrowing },
  ];
  return { entries, loadControl, loadThrowing };
}

export function profileSet(
  profileId: string,
  packages: EffectiveSet['packages']
): EffectiveSetState {
  return {
    status: 'ready',
    set: {
      identity: { userId: 'user-1', teamId: undefined, profileId },
      packages,
    },
  };
}

export const CONTROL_ENABLED: EnabledPackage = {
  id: CONTROL_ID,
  version: '1.0.0',
  installId: 'install-control',
  grantedCapabilities: ['tasks.read'],
};

export const THROWING_ENABLED: EnabledPackage = {
  id: THROWING_ID,
  version: '1.0.0',
  installId: 'install-throwing',
  grantedCapabilities: [],
};

/** Enablement source the test drives, standing in for P7's query. */
export function createFakeEnablement(initial: EffectiveSetState) {
  const [effectiveSet, setEffectiveSet] = createSignal(initial);
  return { source: { effectiveSet }, setEffectiveSet };
}

/** Notification feed that counts live subscriptions. */
export function createFakeNotifications() {
  const listeners = new Set<(n: { id: string; entityId?: string }) => void>();
  const feed: NotificationFeed = {
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  return {
    feed,
    count: () => listeners.size,
    push: (id: string) => {
      for (const listener of [...listeners]) listener({ id });
    },
  };
}

/** Session-update feed that counts live subscriptions, for `session.updated`. */
export function createFakeSessionUpdates() {
  const listeners = new Set<
    (u: { sessionId: string; status: string }) => void
  >();
  const feed: SessionUpdateFeed = {
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  return {
    feed,
    count: () => listeners.size,
    push: (sessionId: string, status: string) => {
      for (const listener of [...listeners]) listener({ sessionId, status });
    },
  };
}

/** Command sink that records palette rows, for tests that skip the hotkey tree. */
export function createFakeCommands() {
  const rows = new Map<string, CommandRow>();
  return {
    sink: {
      register(row: CommandRow) {
        rows.set(row.key, row);
        return () => rows.delete(row.key);
      },
    },
    rows,
  };
}
