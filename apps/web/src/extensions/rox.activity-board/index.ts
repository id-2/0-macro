// Web module of `rox.activity-board` 0.1.1 (current release).
// Adapted from `bb-plugin-agent-board` (MIT); notices in `extensions/rox.activity-board/NOTICE`.

import {
  defineExtension,
  type ExtensionManifest,
  type Handler,
  type Host,
  type HostEvent,
  type ObjectRef,
  type SessionSnapshot,
} from '@rox-one/extension-sdk';
import {
  type ActivityCard,
  applyBoardEvent,
  type BoardColumn,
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

function statusToColumn(status?: string): BoardColumn {
  switch (status) {
    case 'failed':
    case 'error':
      return 'failed';
    case 'waiting':
      return 'attention';
    case 'done':
    case 'completed':
    case 'closed':
    case 'idle':
      return 'completed';
    default:
      return 'working';
  }
}

export function cardFromSessionSnapshot(
  session: SessionSnapshot,
  sequence = Date.now(),
  locale?: string
): ActivityCard {
  const extra = session as SessionSnapshot & {
    model?: string;
    modifiedAt?: string;
  };
  const seq =
    (extra.modifiedAt ? Date.parse(extra.modifiedAt) : Number.NaN) || sequence;
  const rawTitle = session.ref.title ?? session.ref.id;
  const title =
    locale === 'ru' && rawTitle === 'Agent Session'
      ? 'Сессия агента'
      : rawTitle;
  return {
    sessionId: session.ref.id,
    projectId: session.taskId ?? 'workspace',
    projectName: session.taskId ? session.taskId : 'Rox',
    title,
    executorId: extra.model ?? 'Rox',
    executorHealth: session.status === 'failed' ? 'offline' : 'connected',
    column: statusToColumn(session.status),
    sequence: Number.isFinite(seq) ? seq : sequence,
  };
}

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
  host: Host,
  event: HostEvent<{
    disconnected?: boolean;
    card?: ActivityCard;
    nowMs?: number;
    sessionId?: string;
    status?: string;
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
    return;
  }
  const sessionId =
    event.payload.sessionId ??
    (event.subject?.type === 'agent-session' ? event.subject.id : undefined);
  if (!sessionId || host.context.signal.aborted) return;
  if (!host.permissions.has('sessions.read')) return;

  try {
    const snap = await host.data?.sessions?.get?.(sessionId);
    if (snap) {
      applyBoardEvent(
        getBoardState(),
        event.eventId,
        cardFromSessionSnapshot(snap, now, host.context.locale),
        now
      );
      notifyBoard();
      return;
    }
  } catch {
    // Fall back to updating from the status delta below.
  }

  const existing = getBoardState().cardsBySession.get(sessionId);
  const synthesized: ActivityCard = existing
    ? {
        ...existing,
        column: statusToColumn(event.payload.status),
        executorHealth:
          event.payload.status === 'failed' ? 'offline' : 'connected',
        sequence: Math.max(existing.sequence + 1, now),
      }
    : {
        sessionId,
        projectId: 'workspace',
        projectName: 'Rox',
        title: event.subject?.title ?? sessionId,
        executorId: 'Rox',
        executorHealth:
          event.payload.status === 'failed' ? 'offline' : 'connected',
        column: statusToColumn(event.payload.status),
        sequence: now,
      };
  applyBoardEvent(getBoardState(), event.eventId, synthesized, now);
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
