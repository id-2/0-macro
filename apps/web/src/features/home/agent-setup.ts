export type SetupClient = 'claude' | 'chatgpt' | 'cursor' | 'cli' | 'other';
export type SetupCapability = 'local' | 'cloud';
export type SetupStep =
  | 'connect'
  | 'prompt'
  | 'memory'
  | 'history'
  | 'connections'
  | 'workspace'
  | 'complete';
export type SetupRun = {
  id: string;
  client: string;
  capability: SetupCapability;
  state: 'waiting' | 'active' | 'complete' | 'rolled_back';
  nextStep: SetupStep | null;
  completedSteps: string[];
  itemCounts: Record<string, number>;
  preservedCount: number;
};
export type SetupStatus = {
  mcpUrl: string | null;
  connection: { clientName: string; connectedAt: string } | null;
  run: SetupRun | null;
};
export type SetupProvider = {
  id: string;
  label: string;
  connected: boolean;
  requested: boolean;
};
export type SetupConnections = { providers: SetupProvider[]; setupUrl: string };
export type ChatExportJob = {
  jobId: string;
  status: 'queued' | 'processing' | 'complete' | 'failed';
  processed: number;
  total: number | null;
  imported: number;
  duplicates: number;
  error: { code: string; message: string } | null;
};

export function setupScreen(
  run: Pick<SetupRun, 'state' | 'nextStep'> | null | undefined
) {
  if (!run) return 'connect';
  if (run.state === 'complete' || run.state === 'rolled_back') return run.state;
  if (!run.nextStep) return 'expired';
  if (run.state === 'active') return 'progress';
  return run.nextStep === 'prompt' ? 'prompt' : 'connect';
}

export const MAX_CHAT_EXPORT_BYTES = 32 * 1024 * 1024;

export function archiveType(file: Pick<File, 'name' | 'size'>) {
  if (file.size === 0 || file.size > MAX_CHAT_EXPORT_BYTES) return;
  const name = file.name.toLowerCase();
  if (name.endsWith('.zip')) return 'application/zip';
  if (name.endsWith('.json')) return 'application/json';
}

/** Run at most one read at a time; scope it to the caller's open view. */
export function pollAgentSetup<T>(
  read: (signal: AbortSignal) => Promise<T>,
  receive: (value: T) => boolean,
  fail: (error: unknown) => boolean | undefined
) {
  const controller = new AbortController();
  let timeout: ReturnType<typeof setTimeout> | undefined;
  async function readOnce() {
    let again: boolean | undefined;
    try {
      const value = await read(controller.signal);
      if (controller.signal.aborted) return;
      again = receive(value);
    } catch (error) {
      if (controller.signal.aborted) return;
      again = fail(error);
    }
    if (again) timeout = setTimeout(readOnce, 2000);
  }
  void readOnce();
  return () => {
    controller.abort();
    clearTimeout(timeout);
  };
}
