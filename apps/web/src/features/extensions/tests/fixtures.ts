import type {
  ExtensionListing,
  ExtensionRelease,
  InstallState,
  ProfileList,
} from '../core/types';

const ALL_PLATFORMS: ExtensionListing['platforms'] = [
  { platform: 'web', support: 'full' },
  { platform: 'macos', support: 'full' },
  { platform: 'windows', support: 'full' },
  { platform: 'linux', support: 'full' },
  { platform: 'ios', support: 'partial' },
  { platform: 'android', support: 'partial' },
];

export const AGENT_GRAPH_ID = 'rox.agent-graph';
export const DOC_SEARCH_ID = 'rox.doc-search';

/** The owner's scenario package: «Граф агентов». */
export function agentGraphListing(): ExtensionListing {
  return {
    id: AGENT_GRAPH_ID,
    displayName: { en: 'Agent Graph', ru: 'Граф агентов' },
    task: {
      en: 'Shows which agent started which, as a graph',
      ru: 'Показывает в виде графа, какой агент запустил какой',
    },
    example: {
      en: 'Open a session and see its child agents and their tasks',
      ru: 'Откройте сессию и увидите дочерних агентов и их задачи',
    },
    version: '1.2.0',
    categories: ['agents'],
    capabilities: [{ en: 'Draws the agent tree', ru: 'Рисует дерево агентов' }],
    platforms: ALL_PLATFORMS,
    publisher: { id: 'rox', name: 'Rox', verified: true },
    source: { kind: 'adaptation', upstreamName: 'bb agent-graph' },
    license: 'MIT',
    permissions: [
      {
        capability: 'agent_sessions.read',
        title: { en: 'Read agent sessions', ru: 'Чтение сессий агентов' },
        access: 'read',
        scope: 'profile',
        required: true,
        reason: {
          en: 'Reads sessions to draw the graph',
          ru: 'Читает сессии, чтобы построить граф',
        },
      },
      {
        capability: 'tasks.read',
        title: { en: 'Read tasks', ru: 'Чтение задач' },
        access: 'read',
        scope: 'profile',
        required: false,
        reason: {
          en: 'Shows each agent’s task',
          ru: 'Показывает задачу каждого агента',
        },
      },
    ],
    connections: [],
    dependencies: [],
    access: 'read',
    compat: { ok: true },
    firstRun: {
      label: { en: 'Open the agent graph', ru: 'Открыть граф агентов' },
    },
  };
}

export function docSearchListing(): ExtensionListing {
  return {
    ...agentGraphListing(),
    id: DOC_SEARCH_ID,
    displayName: { en: 'Document Search', ru: 'Поиск по документам' },
    task: {
      en: 'Finds passages in documents',
      ru: 'Находит фрагменты в документах',
    },
    version: '0.4.0',
    categories: ['documents'],
    permissions: [],
  };
}

export const AGENT_GRAPH_RELEASES: ExtensionRelease[] = [
  {
    version: '1.2.0',
    publishedAt: '2026-11-20T10:00:00Z',
    changes: { en: 'Shows task titles', ru: 'Показывает названия задач' },
    contentHash: 'sha256:1200',
    revoked: false,
  },
  {
    version: '1.1.0',
    publishedAt: '2026-10-01T10:00:00Z',
    contentHash: 'sha256:1100',
    revoked: false,
  },
];

export const PROFILES: ProfileList = {
  selectedId: 'p-personal',
  profiles: [
    {
      id: 'p-personal',
      name: 'Personal',
      kind: 'personal',
      isDefault: true,
      installedCount: 0,
    },
    {
      id: 'p-team',
      name: 'Team',
      kind: 'team',
      isDefault: false,
      installedCount: 0,
    },
  ],
};

/** An installed, enabled, healthy package; override what a case needs. */
export function installState(
  overrides: Partial<InstallState> = {}
): InstallState {
  return {
    installed: true,
    enabled: true,
    activeVersion: '1.2.0',
    previousVersion: null,
    canRollback: false,
    restartPending: null,
    health: { status: 'ok' },
    update: null,
    policy: { allowed: true },
    grants: [
      {
        capability: 'agent_sessions.read',
        scope: 'profile',
        status: 'granted',
      },
      { capability: 'tasks.read', scope: 'profile', status: 'granted' },
    ],
    missingConnections: [],
    ...overrides,
  };
}
