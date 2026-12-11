// Web module of `rox.ext.conversation-titles` (v0.1.1, D20).
// Server event handler & background sweep run in `crates/extension_packages/src/conversation_titles`.
// Adapted from @deepseek-ai/dsh-experimental-session-titles-bundle (MIT, rev da0d9842).

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import { deleteExtensionData, pinTitle } from './model';
import { closeRefresh, openRefresh, publishRefresh } from './refresh';
import manifest from './rox-extension.json';
import { SettingsPage } from './views';

async function refreshTitleCommand(host: Host): Promise<void> {
  host.ui.toast('ui_title_unchanged');
}

async function pinTitleAction(host: Host, objects: ObjectRef[]): Promise<void> {
  const target = objects[0];
  if (!target) return;
  await pinTitle(host, target.id);
  host.ui.toast('ui_title_pinned_toast');
}

function onSessionUpdated(
  _host: Host,
  event: HostEvent<{ sessionId?: string }>
): void {
  if (typeof event.payload.sessionId === 'string') {
    publishRefresh(event.payload.sessionId);
  }
}

export async function diagnose(
  host: Host
): Promise<{ code: string; messageKey: string }[]> {
  const problems: { code: string; messageKey: string }[] = [];
  if (
    !host.permissions.has('sessions.read') ||
    !host.permissions.has('sessions.write') ||
    !host.permissions.has('model.call')
  ) {
    problems.push({
      code: 'permission_revoked',
      messageKey: 'error_permission_denied',
    });
  }
  const words = host.settings.get<number>('target-words');
  const cjk = host.settings.get<number>('target-cjk-characters');
  const maxBytes = host.settings.get<number>('max-input-bytes');
  const maxTokens = host.settings.get<number>('max-output-tokens');
  const timeoutMs = host.settings.get<number>('timeout-ms');
  const minPrompts = host.settings.get<number>('min-prompts-before-retitle');
  if (
    typeof words !== 'number' ||
    words < 1 ||
    words > 20 ||
    typeof cjk !== 'number' ||
    cjk < 2 ||
    cjk > 40 ||
    typeof maxBytes !== 'number' ||
    maxBytes < 256 ||
    maxBytes > 32768 ||
    typeof maxTokens !== 'number' ||
    maxTokens < 8 ||
    maxTokens > 128 ||
    typeof timeoutMs !== 'number' ||
    timeoutMs < 1000 ||
    timeoutMs > 60000 ||
    typeof minPrompts !== 'number' ||
    minPrompts < 1 ||
    minPrompts > 10
  ) {
    problems.push({
      code: 'invalid_input',
      messageKey: 'error_invalid_settings',
    });
  }
  return problems;
}

export { deleteExtensionData };

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    refreshTitleCommand,
    pinTitleAction,
    settingsPage: SettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {
    openRefresh();
  },
  deactivate() {
    closeRefresh();
  },
  diagnose,
});
