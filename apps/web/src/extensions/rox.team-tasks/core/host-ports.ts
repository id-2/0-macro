/**
 * Two host calls this package needs that SDK 0.1 (P2 index.ts) does not yet
 * declare. They are requested from the SDK owner (see README, Requests R1, R2).
 * Until they land, a missing call fails with `host_unavailable`, never silently.
 */
import type { CallErrorCode, Host, ObjectRef } from '@macro-inc/extension-sdk';

export class ExtensionHostError extends Error {
  override readonly name = 'ExtensionError';
  constructor(
    readonly code: CallErrorCode | 'preset_not_found' | 'session_not_attached'
  ) {
    super(code);
  }
}

export type TeamTasksHost = {
  sessions: {
    /** R1, checked against `tasks.write`: PUT /agent-sessions/{id}/task; `null` detaches. */
    setTask(request: {
      sessionId: string;
      taskId: string | null;
    }): Promise<void>;
  };
  ui: {
    /** R2: opens `target` in a split next to the pane that shows `beside`. */
    openBeside(target: ObjectRef, beside: ObjectRef): Promise<void>;
  };
};

export function teamTasksHost(host: Host): TeamTasksHost {
  const data = host.data as unknown as {
    sessions: Partial<TeamTasksHost['sessions']>;
  };
  const ui = host.ui as unknown as Partial<TeamTasksHost['ui']>;
  const missing = () =>
    Promise.reject(new ExtensionHostError('host_unavailable'));
  return {
    sessions: { setTask: (r) => data.sessions.setTask?.(r) ?? missing() },
    ui: { openBeside: (t, b) => ui.openBeside?.(t, b) ?? missing() },
  };
}
