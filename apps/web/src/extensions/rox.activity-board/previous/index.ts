// Previous release `0.1.0` web module of `rox.activity-board` (rollback target).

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
} from '../model';
import {
  ActivityBoardPanel,
  ActivityBoardSettingsPage,
  getBoardState,
  notifyBoard,
  resetBoardState,
  SessionBoardPanel,
} from '../views';
import manifest from './rox-extension.json';

async function openBoard(host: Host): Promise<void> {
  await host.ui.open('activity-board');
}

async function dismissAttention(
  host: Host,
  objects: ObjectRef[]
): Promise<void> {
  if (objects[0]) await dismissAttentionCard(host, objects[0].id);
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
  if (event.payload.disconnected) markSourceDisconnected(getBoardState(), now);
  else if (event.payload.card)
    applyBoardEvent(getBoardState(), event.eventId, event.payload.card, now);
  notifyBoard();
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
  deactivate() {
    resetBoardState();
  },
  async diagnose(host: Host) {
    return host.permissions.has('sessions.read')
      ? []
      : [{ code: 'permission_revoked', messageKey: 'error_permission_denied' }];
  },
});
