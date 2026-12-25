// Web module of `rox.activity-board`.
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
  type CiStatus,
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

function parseCiStatus(raw: unknown): CiStatus | undefined {
  if (raw === 'passing' || raw === 'pending' || raw === 'failing') return raw;
  return undefined;
}

export function cardFromSessionSnapshot(
  session: SessionSnapshot,
  sequence = Date.now(),
  locale?: string
): ActivityCard {
  const extra = session as SessionSnapshot & {
    model?: string;
    modifiedAt?: string;
    prNumber?: number;
    prUrl?: string;
    ciStatus?: string;
    attentionReason?: string;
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
    taskId: session.taskId,
    prNumber:
      typeof extra.prNumber === 'number' && Number.isFinite(extra.prNumber)
        ? extra.prNumber
        : undefined,
    prUrl: typeof extra.prUrl === 'string' ? extra.prUrl : undefined,
    ciStatus: parseCiStatus(extra.ciStatus),
    attentionReason:
      typeof extra.attentionReason === 'string'
        ? extra.attentionReason
        : undefined,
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
  getBoardState().dismissedSessions.add(target.id);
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
    taskId?: string;
    prNumber?: number;
    ciStatus?: CiStatus;
    attentionReason?: string;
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
  const taskId = event.payload.taskId ?? existing?.taskId;
  const synthesized: ActivityCard = existing
    ? {
        ...existing,
        column: statusToColumn(event.payload.status),
        executorHealth:
          event.payload.status === 'failed' ? 'offline' : 'connected',
        taskId,
        prNumber: event.payload.prNumber ?? existing.prNumber,
        ciStatus: parseCiStatus(event.payload.ciStatus) ?? existing.ciStatus,
        attentionReason:
          event.payload.attentionReason ?? existing.attentionReason,
        sequence: Math.max(existing.sequence + 1, now),
      }
    : {
        sessionId,
        projectId: taskId ?? 'workspace',
        projectName: taskId ?? 'Rox',
        title: event.subject?.title ?? sessionId,
        executorId: 'Rox',
        executorHealth:
          event.payload.status === 'failed' ? 'offline' : 'connected',
        column: statusToColumn(event.payload.status),
        taskId,
        prNumber: event.payload.prNumber,
        ciStatus: parseCiStatus(event.payload.ciStatus),
        attentionReason: event.payload.attentionReason,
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
