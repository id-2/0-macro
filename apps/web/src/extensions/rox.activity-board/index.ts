// Web module of `rox.activity-board` 0.1.1 (current release).
// Adapted from `bb-plugin-agent-board` (MIT); notices in `extensions/rox.activity-board/NOTICE`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
} from '@macro-inc/extension-sdk';
import {
  type ActivityCard,
  applyBoardEvent,
  dismissAttentionCard,
  markSourceDisconnected,
} from './model';
import manifest from './rox-extension.json';
import {
  ActivityBoardPanel,
  ActivityBoardSettingsPage,
  getBoardState,
  notifyBoard,
  resetBoardState,
  SessionBoardPanel,
} from './views';

async function openBoard(host: Host): Promise<void> {
  await host.ui.open('activity-board');
}

async function dismissAttention(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  const target = objects[0];
  if (!target) return;
  await dismissAttentionCard(host, target.id);
  notifyBoard();
}

async function onSessionUpdated(
  _host: Host,
  event: HostEvent<{
    disconnected?: boolean;
    card?: ActivityCard;
    nowMs?: number;
  }>
): Promise<void> {
  const now = event.payload.nowMs ?? Date.now();
  if (event.payload.disconnected) {
    markSourceDisconnected(getBoardState(), now);
    notifyBoard();
    return;
  }
  if (event.payload.card) {
    applyBoardEvent(getBoardState(), event.eventId, event.payload.card, now);
    notifyBoard();
  }
}

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    activityBoardPanel: ActivityBoardPanel,
    sessionBoardPanel: SessionBoardPanel,
    dismissAttention: dismissAttention as Handler,
    openBoard,
    settingsPage: ActivityBoardSettingsPage,
    onSessionUpdated: onSessionUpdated as Handler,
  },
  activate() {},
  deactivate() {
    resetBoardState();
  },
  async diagnose(host: Host) {
    const problems: { code: string; messageKey: string }[] = [];
    if (!host.permissions.has('sessions.read')) {
      problems.push({
        code: 'permission_revoked',
        messageKey: 'error_permission_denied',
      });
    }
    if (!getBoardState().sourceConnected) {
      problems.push({ code: 'source_lost', messageKey: 'error_source_lost' });
    }
    return problems;
  },
});
