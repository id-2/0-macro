/**
 * Thin host port helpers for `rox.team-tasks`.
 * SDK v0.2 declares `sessions.setTask` and `ui.openBeside`; if an older host
 * omits either call at runtime, fail explicitly with `host_unavailable`.
 */
import type { CallErrorCode, Host, ObjectRef } from '@rox-one/extension-sdk';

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
    /** Checked against `sessions.link` (or `tasks.write` on legacy hosts): `null` detaches. */
    setTask(request: {
      sessionId: string;
      taskId: string | null;
    }): Promise<void>;
  };
  ui: {
    /** Opens `target` in a split next to the pane that shows `beside`. */
    openBeside(target: ObjectRef, beside: ObjectRef): Promise<void>;
  };
};

export function teamTasksHost(host: Host): TeamTasksHost {
  const data = host.data as unknown as {
    sessions?: Partial<TeamTasksHost['sessions']>;
  };
  const ui = host.ui as unknown as Partial<TeamTasksHost['ui']>;
  const missing = () =>
    Promise.reject(new ExtensionHostError('host_unavailable'));
  return {
    sessions: { setTask: (r) => data.sessions?.setTask?.(r) ?? missing() },
    ui: { openBeside: (t, b) => ui.openBeside?.(t, b) ?? missing() },
  };
}
