// Web module for `rox.agent-session-inspector` (dossier D13, version 0.1.1).
// Package ID normalized from dossier `rox.agent.session-inspector` to
// `rox.agent-session-inspector` to comply with P2 `PackageId` single-dot rule.
//
// Rewritten from the design of @deepseek-ai/dsh-experimental-inspector-profile
// (MIT, Copyright (c) 2026 DeepSeek) at commit da0d9842537f4ce472691d53ad9467eaa5a0b0a8.
// Notices: extensions/rox.agent-session-inspector/NOTICE.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  closeInspectorHub,
  notifyInspectorRefresh,
  openInspectorHub,
} from './core/store';
import manifestJson from './rox-extension.json';
import { InspectorPanel, SettingsPage } from './views';

export { buildDiagnosticsExport } from './core/export';
export {
  buildSessionInspection,
  filterEvents,
  loadAccessibleInspection,
  locateFailure,
} from './core/model';
export { HIDDEN_TOKEN, redactString, sanitizePayload } from './core/redact';
export { deletePackageData } from './core/store';

async function openInInspectorAction(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('inspector', objects[0]);
}

async function exportDiagnosticsCommand(host: Host): Promise<void> {
  if (!host.permissions.has('sessions.read')) {
    host.ui.toast('error_no_permission');
    return;
  }
  await host.ui.open('inspector');
  host.ui.toast('toast_export_ready');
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
  notifyInspectorRefresh(sessionId);
}

async function diagnose(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  return host.permissions.has('sessions.read')
    ? []
    : [{ code: 'permission_revoked', messageKey: 'error_no_permission' }];
}

export default defineExtension(manifestJson as unknown as ExtensionManifest, {
  handlers: {
    inspectorPanel: InspectorPanel,
    openInInspectorAction,
    exportDiagnosticsCommand,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openInspectorHub();
  },
  deactivate() {
    closeInspectorHub();
  },
  diagnose,
});
