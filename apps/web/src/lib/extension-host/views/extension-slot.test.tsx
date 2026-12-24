/**
 * @vitest-environment jsdom
 */

import type {
  SlotHandler,
  SlotId,
  SlotProps,
  SlotPropsMap,
} from '@rox-one/extension-sdk';
import surfacesCatalog from '@rox-one/extension-sdk/surfaces.json';
import { cleanup, render, screen } from '@solidjs/testing-library';
import { createRoot } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ExtensionHostContextProvider } from '../context/extension-host-context';
import {
  CONTRIBUTION_KINDS,
  type EnabledPackage,
  type ExtensionEntry,
  HOST_EVENT_TOPICS,
  type HostManifest,
} from '../core/types';
import { HOTKEY_COMMAND_SINK } from '../hotkey-command-sink';
import { createExtensionHost, type ExtensionHost } from '../primitives/host';
import {
  createFakeEnablement,
  createFakeNotifications,
  createFakeSessionUpdates,
  profileSet,
} from '../tests/control-package';
import { AdditiveSlot, ExclusiveSlot } from './extension-slot';

const SURFACES_PKG_ID = 'test.surfaces';

const SURFACES_MANIFEST: HostManifest = {
  manifestVersion: '0.2',
  id: SURFACES_PKG_ID,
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
  platforms: ['web', 'desktop'],
  locales: { namespace: 'extTestSurfaces', supported: ['en'] },
  permissions: [],
  settings: [],
  license: 'MIT',
  source: { kind: 'original' },
  contributions: [
    {
      kind: 'slot',
      id: 'header-badge',
      titleKey: 'headerBadge',
      slot: 'object-header-badge',
      mode: 'additive',
      objectTypes: ['document'],
      handler: 'HeaderBadge',
    },
    {
      kind: 'slot',
      id: 'message-footer',
      titleKey: 'messageFooter',
      slot: 'chat-message-footer',
      mode: 'additive',
      handler: 'MessageFooter',
    },
    {
      kind: 'slot',
      id: 'composer-chip',
      titleKey: 'composerChip',
      slot: 'composer-accessory',
      mode: 'additive',
      handler: 'ComposerChip',
    },
    {
      kind: 'slot',
      id: 'status-pill',
      titleKey: 'statusPill',
      slot: 'status-bar-item',
      mode: 'additive',
      handler: 'StatusPill',
    },
    {
      kind: 'slot',
      id: 'sql-code',
      titleKey: 'sqlCode',
      slot: 'chat-code-block',
      mode: 'exclusive',
      qualifiers: ['sql'],
      handler: 'SqlCode',
    },
    {
      kind: 'slot',
      id: 'pdf-preview',
      titleKey: 'pdfPreview',
      slot: 'document-preview',
      mode: 'exclusive',
      qualifiers: ['pdf'],
      handler: 'PdfPreview',
    },
  ],
};

const SURFACES_ENABLED: EnabledPackage = {
  id: SURFACES_PKG_ID,
  version: '1.0.0',
  installId: '22222222-2222-4222-8222-222222222222',
  grantedCapabilities: [],
};

const HeaderBadge: SlotHandler = (input: SlotProps) => {
  const props = input.props as SlotPropsMap['object-header-badge'];
  return <span data-testid="slot-header-badge">badge:{props.target.id}</span>;
};

const MessageFooter: SlotHandler = (input: SlotProps) => {
  const props = input.props as SlotPropsMap['chat-message-footer'];
  return (
    <span data-testid="slot-message-footer">footer:{props.messageId}</span>
  );
};

const ComposerChip: SlotHandler = (input: SlotProps) => {
  const props = input.props as SlotPropsMap['composer-accessory'];
  return (
    <span data-testid="slot-composer-accessory">
      composer:{props.sessionId ?? 'none'}
    </span>
  );
};

const StatusPill: SlotHandler = () => (
  <span data-testid="slot-status-bar">status:live</span>
);

const SqlCode: SlotHandler = (input: SlotProps) => {
  const props = input.props as SlotPropsMap['chat-code-block'];
  return <pre data-testid="slot-sql-code">{props.code}</pre>;
};

const PdfPreview: SlotHandler = (input: SlotProps) => {
  const props = input.props as SlotPropsMap['document-preview'];
  return (
    <div data-testid="slot-pdf-preview">
      preview:{props.documentType}:{props.target.id}
    </div>
  );
};

const SURFACES_ENTRY: ExtensionEntry = {
  id: SURFACES_PKG_ID,
  version: '1.0.0',
  load: async () => ({
    default: {
      handlers: {
        HeaderBadge,
        MessageFooter,
        ComposerChip,
        StatusPill,
        SqlCode,
        PdfPreview,
      },
    },
  }),
};

const ALL_SLOT_IDS: readonly SlotId[] = [
  'app-overlay',
  'approval-detail',
  'browser-toolbar-action',
  'chat-code-block',
  'chat-message-action',
  'chat-message-footer',
  'chat-message-meta',
  'composer-accessory',
  'composer-send-menu',
  'diff-renderer',
  'document-preview',
  'entity-row-badge',
  'home-section',
  'message-directive',
  'object-header-badge',
  'pane-header-action',
  'pane-inspector-section',
  'pending-interaction',
  'provider-icon',
  'session-row-action',
  'session-row-status',
  'settings-section',
  'sidebar-footer-disclosure',
  'status-bar-item',
  'task-card',
  'thread-header-row',
  'tool-result-view',
];

const disposes: (() => void)[] = [];

async function mountHost(
  holders: Record<string, string> = {}
): Promise<ExtensionHost> {
  const initial = profileSet('profile-a', [SURFACES_ENABLED]);
  if (initial.status !== 'ready') {
    throw new Error('expected ready effective set');
  }
  const enablement = createFakeEnablement({
    ...initial,
    set: { ...initial.set, slotHolders: holders },
  });
  const notifications = createFakeNotifications();
  const sessionUpdates = createFakeSessionUpdates();
  const host = createRoot((dispose) => {
    disposes.push(dispose);
    return createExtensionHost({
      enablement: enablement.source,
      entries: [SURFACES_ENTRY],
      manifests: [SURFACES_MANIFEST],
      platform: 'web',
      commands: HOTKEY_COMMAND_SINK,
      translate: (ns, key) => `${ns}.${key}`,
      notifications: notifications.feed,
      sessionUpdates: sessionUpdates.feed,
      transport: {
        send: async () => ({ status: 200, body: { value: {} } }),
      },
      openBeside: () => {},
      protectedSurface: () => false,
      surfacesEnabled: () => true,
    });
  });
  await vi.waitFor(() =>
    expect(host.health(SURFACES_PKG_ID)?.state).toBe('enabled')
  );
  return host;
}

afterEach(() => {
  cleanup();
  while (disposes.length > 0) {
    disposes.pop()?.();
  }
});

describe('AdditiveSlot and ExclusiveSlot mounted places', () => {
  it('renders additive places and filters object-header-badge by objectType', async () => {
    const host = await mountHost();

    render(() => (
      <ExtensionHostContextProvider host={host}>
        <div>
          <AdditiveSlot
            slot="object-header-badge"
            objectType="document"
            props={{
              target: { type: 'document', id: 'doc-42', title: 'Spec' },
            }}
          />
          <AdditiveSlot
            slot="object-header-badge"
            objectType="task"
            props={{
              target: { type: 'task', id: 'task-99', title: 'Ignored' },
            }}
          />
          <AdditiveSlot
            slot="chat-message-footer"
            props={{
              messageId: 'msg-7',
              sessionId: 'sess-1',
              role: 'assistant',
            }}
          />
          <AdditiveSlot
            slot="composer-accessory"
            props={{ sessionId: 'sess-1' }}
          />
          <AdditiveSlot slot="status-bar-item" props={{}} />
        </div>
      </ExtensionHostContextProvider>
    ));

    expect((await screen.findByTestId('slot-header-badge')).textContent).toBe(
      'badge:doc-42'
    );
    expect(screen.queryByText('badge:task-99')).toBeNull();
    expect((await screen.findByTestId('slot-message-footer')).textContent).toBe(
      'footer:msg-7'
    );
    expect(
      (await screen.findByTestId('slot-composer-accessory')).textContent
    ).toBe('composer:sess-1');
    expect((await screen.findByTestId('slot-status-bar')).textContent).toBe(
      'status:live'
    );
  });

  it('renders exclusive chat-code-block and document-preview holders and falls back to builtin for unmatched qualifiers', async () => {
    const host = await mountHost({
      'chat-code-block:sql': `${SURFACES_PKG_ID}/sql-code`,
      'document-preview:pdf': `${SURFACES_PKG_ID}/pdf-preview`,
    });

    render(() => (
      <ExtensionHostContextProvider host={host}>
        <div>
          <ExclusiveSlot
            slot="chat-code-block"
            qualifier="sql"
            props={{ language: 'sql', code: 'SELECT 1;' }}
            builtin={() => <code data-testid="builtin-sql">builtin-sql</code>}
          />
          <ExclusiveSlot
            slot="chat-code-block"
            qualifier="rust"
            props={{ language: 'rust', code: 'fn main() {}' }}
            builtin={() => <code data-testid="builtin-rust">builtin-rust</code>}
          />
          <ExclusiveSlot
            slot="document-preview"
            qualifier="pdf"
            props={{
              target: { type: 'document', id: 'file-1', title: 'Report.pdf' },
              documentType: 'pdf',
            }}
            builtin={() => (
              <div data-testid="builtin-pdf">builtin-pdf-preview</div>
            )}
          />
          <ExclusiveSlot
            slot="document-preview"
            qualifier="csv"
            props={{
              target: { type: 'document', id: 'file-2', title: 'Data.csv' },
              documentType: 'csv',
            }}
            builtin={() => (
              <div data-testid="builtin-csv">builtin-csv-preview</div>
            )}
          />
        </div>
      </ExtensionHostContextProvider>
    ));

    expect((await screen.findByTestId('slot-sql-code')).textContent).toBe(
      'SELECT 1;'
    );
    expect(screen.queryByTestId('builtin-sql')).toBeNull();
    expect(screen.getByTestId('builtin-rust').textContent).toBe('builtin-rust');

    expect((await screen.findByTestId('slot-pdf-preview')).textContent).toBe(
      'preview:pdf:file-1'
    );
    expect(screen.queryByTestId('builtin-pdf')).toBeNull();
    expect(screen.getByTestId('builtin-csv').textContent).toBe(
      'builtin-csv-preview'
    );
  });
});

describe('generated surfaces.json catalog contract', () => {
  it('covers all 27 SlotIds, 19 ContributionKinds, host events, transforms, capabilities, and safeMode', () => {
    expect(surfacesCatalog.slots.map((s) => s.id).sort()).toEqual(
      [...ALL_SLOT_IDS].sort()
    );
    expect(surfacesCatalog.contributionKinds.map((k) => k.kind).sort()).toEqual(
      [...CONTRIBUTION_KINDS].sort()
    );
    expect(
      surfacesCatalog.hooks.events
        .filter((e) => e.runsOn.includes('web'))
        .map((e) => e.name)
        .sort()
    ).toEqual([...HOST_EVENT_TOPICS].sort());
    expect(surfacesCatalog.transforms.targets.map((t) => t.target)).toEqual([
      'task-list',
      'conversation-list',
      'message-list',
    ]);
    expect(surfacesCatalog.capabilities.length).toBeGreaterThanOrEqual(21);
    expect(surfacesCatalog.safeMode.agentCanEnter).toBe(true);
    expect(surfacesCatalog.safeMode.agentCanExit).toBe(false);
  });
});
