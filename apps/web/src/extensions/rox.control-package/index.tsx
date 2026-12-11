/**
 * Independent acceptance control test package (`rox.control-package`).
 *
 * Proves that a package declaring a command, a side-panel and a host event
 * handler integrates end-to-end through the standard `@macro-inc/extension-sdk`
 * contract with zero special-casing in host business logic.
 *
 * Excluded from the 50 curated catalog adaptations (CONTRACT-v0.1 Q12).
 */
import {
  type ComponentProps,
  defineExtension,
  type ExtensionManifest,
  type Host,
  type HostEvent,
} from '@macro-inc/extension-sdk';
import manifestJson from './rox-extension.json';

export const CONTROL_PACKAGE_ID = 'rox.control-package';
export const CONTROL_STORAGE_KEY = 'control:state';

export interface ControlRecordedEvent {
  readonly eventId: string;
  readonly name: string;
  readonly occurredAt: string;
  readonly subjectId?: string;
}

export interface ControlPackageState {
  readonly active: boolean;
  readonly installId?: string;
  readonly pingCount: number;
  readonly lastPingMarker?: string;
  readonly lastTaskCount?: number;
  readonly events: readonly ControlRecordedEvent[];
}

interface MutableControlStore {
  active: boolean;
  installId?: string;
  pingCount: number;
  lastPingMarker?: string;
  lastTaskCount?: number;
  seenEventIds: Set<string>;
  events: ControlRecordedEvent[];
  unsubPermissions?: () => void;
  unsubSettings?: () => void;
}

function createEmptyStore(): MutableControlStore {
  return {
    active: false,
    installId: undefined,
    pingCount: 0,
    lastPingMarker: undefined,
    lastTaskCount: undefined,
    seenEventIds: new Set<string>(),
    events: [],
    unsubPermissions: undefined,
    unsubSettings: undefined,
  };
}

let store: MutableControlStore = createEmptyStore();

/** Read-only snapshot for tests and panel rendering. */
export function getControlPackageState(): ControlPackageState {
  return {
    active: store.active,
    installId: store.installId,
    pingCount: store.pingCount,
    lastPingMarker: store.lastPingMarker,
    lastTaskCount: store.lastTaskCount,
    events: [...store.events],
  };
}

async function persistState(host: Host): Promise<void> {
  await host.storage.set(CONTROL_STORAGE_KEY, {
    pingCount: store.pingCount,
    lastPingMarker: store.lastPingMarker ?? null,
    lastTaskCount: store.lastTaskCount ?? null,
    eventIds: [...store.seenEventIds],
  });
}

async function runControlPing(host: Host): Promise<void> {
  if (host.context.signal.aborted || !store.active) {
    return;
  }

  // Exercise a real capability-checked host data call (`tasks.read`).
  const tasks = await host.data.tasks.list({ limit: 5 });
  const prefix = host.settings.get<string>('marker-prefix') || 'ctrl';
  store.pingCount += 1;
  store.lastTaskCount = tasks.length;
  store.lastPingMarker = `${prefix}:${store.pingCount}:${tasks.length}`;

  await persistState(host);
  host.log.info('control_ping_ok', {
    pingCount: store.pingCount,
    tasksCount: tasks.length,
  });
  host.ui.toast('toast_ping_done', {
    marker: store.lastPingMarker,
    count: tasks.length,
  });
  await host.ui.open('control-panel');
}

async function onControlEvent(host: Host, event: HostEvent): Promise<void> {
  if (host.context.signal.aborted || !store.active) {
    return;
  }

  // Idempotent on `eventId`: redelivery must not duplicate entries.
  if (store.seenEventIds.has(event.eventId)) {
    return;
  }

  store.seenEventIds.add(event.eventId);
  store.events.push({
    eventId: event.eventId,
    name: event.name,
    occurredAt: event.occurredAt,
    subjectId: event.subject?.id,
  });
  await persistState(host);
  host.log.info('control_event_recorded', {
    totalEvents: store.events.length,
  });
}

/**
 * Side-panel component rendered by the Rox host without custom host wiring.
 * Uses pure Solid/DOM-safe markup and reads localized labels via `host.ui.t`.
 */
export function ControlPanel(props: ComponentProps) {
  const snapshot = getControlPackageState();
  const targetLabel = props.target
    ? `${props.target.type}:${props.target.id}`
    : props.host.ui.t('panel_no_target');

  return (
    <section
      data-testid="rox-control-package-panel"
      aria-label={props.host.ui.t('panel_title')}
    >
      <header>
        <h3>{props.host.ui.t('panel_title')}</h3>
        <span data-testid="rox-control-install-id">
          {props.host.context.installId}
        </span>
      </header>
      <dl>
        <dt>{props.host.ui.t('panel_target_label')}</dt>
        <dd data-testid="rox-control-target">{targetLabel}</dd>
        <dt>{props.host.ui.t('panel_ping_count_label')}</dt>
        <dd data-testid="rox-control-ping-count">{snapshot.pingCount}</dd>
        <dt>{props.host.ui.t('panel_last_marker_label')}</dt>
        <dd data-testid="rox-control-last-marker">
          {snapshot.lastPingMarker ?? props.host.ui.t('panel_none')}
        </dd>
        <dt>{props.host.ui.t('panel_event_count_label')}</dt>
        <dd data-testid="rox-control-event-count">{snapshot.events.length}</dd>
      </dl>
    </section>
  );
}

const manifest = manifestJson as unknown as ExtensionManifest;

export default defineExtension(manifest, {
  async activate(host: Host) {
    store = createEmptyStore();
    store.active = true;
    store.installId = host.context.installId;

    const saved = await host.storage.get<{
      pingCount?: number;
      lastPingMarker?: string | null;
      lastTaskCount?: number | null;
      eventIds?: string[];
    }>(CONTROL_STORAGE_KEY);

    if (saved?.value) {
      store.pingCount = saved.value.pingCount ?? 0;
      store.lastPingMarker = saved.value.lastPingMarker ?? undefined;
      store.lastTaskCount = saved.value.lastTaskCount ?? undefined;
      for (const id of saved.value.eventIds ?? []) {
        store.seenEventIds.add(id);
      }
    }

    store.unsubPermissions = host.permissions.onChange(() => {
      if (!host.permissions.has('tasks.read')) {
        host.log.warn('control_permission_revoked');
      }
    });
    store.unsubSettings = host.settings.onChange((key) => {
      host.log.info('control_setting_changed', { key });
    });

    host.log.info('control_activated', {
      hasTasksRead: host.permissions.has('tasks.read'),
    });
  },

  deactivate(host: Host) {
    store.unsubPermissions?.();
    store.unsubSettings?.();
    store = createEmptyStore();
    host.log.info('control_deactivated');
  },

  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!store.active) {
      problems.push({ code: 'not_active', messageKey: 'diag_not_active' });
    }
    if (!host.permissions.has('tasks.read')) {
      problems.push({
        code: 'permission_missing',
        messageKey: 'diag_permission_missing',
      });
    }
    return problems;
  },

  handlers: {
    runControlPing,
    controlPanel: ControlPanel,
    onControlEvent,
  },
});
