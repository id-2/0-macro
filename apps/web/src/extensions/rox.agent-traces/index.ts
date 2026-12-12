// Web module for `rox.agent-traces` (version 0.1.1).
//
// Adapted from charpeni/bb-plugins `plugins/agent-traces` (MIT, Copyright (c)
// 2026 Nicolas Charpentier) at commit 3857b64acb859ac7d4d3273a753af83d731ba1ce.
// Notices: extensions/rox.agent-traces/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@rox-one/extension-sdk';
import {
  closeTraceHub,
  notifyTraceRefresh,
  openTraceHub,
  refreshSessionTraces,
} from './core/store';
import manifestJson from './rox-extension.json';
import { SettingsPage, TracePanel, TracesOverviewPanel } from './views';

export { findSlowestCall, laneBreakdown, turnStats } from './core/breakdown';
export { toOtlp, turnSnapshotHtml } from './core/export';
export { scrubText } from './core/redact';
export { deletePackageData } from './core/store';
export { buildTurnsFromFrames } from './core/trace';

async function openTraceAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('trace', objects[0]);
}

async function openTraceCommand(host: Host): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('traces-overview');
}

async function onSessionUpdated(
  host: Host,
  event: HostEvent<{ sessionId?: string }>
): Promise<void> {
  if (host.context.signal.aborted || !host.permissions.has('sessions.read'))
    return;
  const sessionId =
    event.payload.sessionId ??
    (event.subject?.type === 'agent-session' ? event.subject.id : undefined);
  if (!sessionId) return;
  await refreshSessionTraces(host, sessionId);
  notifyTraceRefresh(sessionId);
}

async function diagnose(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const problems: { code: string; messageKey: string }[] = [];
  if (!host.permissions.has('sessions.read')) {
    problems.push({
      code: 'permission_revoked',
      messageKey: 'error_no_permission',
    });
  }
  const autoExport = Boolean(host.settings.get<boolean>('auto-export'));
  const endpoint = host.settings.get<string>('otlp-endpoint') ?? '';
  if (
    autoExport &&
    endpoint.length > 0 &&
    !host.permissions.has('network.connect')
  ) {
    problems.push({
      code: 'permission_denied',
      messageKey: 'error_export_blocked',
    });
  }
  return problems;
}

export default defineExtension(manifestJson as unknown as ExtensionManifest, {
  handlers: {
    tracePanel: TracePanel,
    tracesOverviewPanel: TracesOverviewPanel,
    openTraceAction,
    openTraceCommand,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openTraceHub();
  },
  deactivate() {
    closeTraceHub();
  },
  diagnose,
});
