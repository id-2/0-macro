import { fireAndForget } from '@core/util/fireAndForget';
import { catchToResult } from '@core/util/result';
import { Telemetry } from '@rox-one/observability';

async function withDeadline(send: () => Promise<void>) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      send(),
      new Promise<never>((_, reject) => {
        timer = setTimeout(
          () => reject(new Error('Activity IPC timeout')),
          2000
        );
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}

// Keep one queue across account changes. Only a reset and the newest
// snapshot may wait behind the in-flight report.
export function createActivityReporter<Report>(
  publish: (payload: Report) => Promise<void>,
  reset: (payload: Report) => boolean,
  surface: string
) {
  const queue: { payload: Report; force: boolean; retry?: boolean }[] = [];
  let sending = false;
  let delivered: string | undefined;

  async function flush() {
    if (sending) return;
    sending = true;
    try {
      while (queue.length) {
        const item = queue.shift();
        if (!item) break;
        const { payload } = item;
        const key = JSON.stringify(payload);
        if (!item.force && delivered === key) continue;
        const result = await catchToResult(() =>
          withDeadline(() => publish(payload))
        );
        if (result.isOk()) {
          delivered = key;
          continue;
        }
        delivered = undefined;
        // Sign-out may be the last event. Retry once, never replay stale totals.
        if (!item.retry && (reset(payload) || !queue.length)) {
          queue.unshift({ ...item, retry: true });
        } else {
          Telemetry.error(result.error, { surface });
        }
      }
    } finally {
      sending = false;
    }
  }

  return (payload: Report, force = false) => {
    const last = queue.at(-1);
    if (reset(payload)) queue.length = 0;
    else if (last && !reset(last.payload)) {
      const replaced = queue.pop();
      force ||= !!replaced?.force;
    }
    queue.push({ payload, force });
    fireAndForget(flush(), surface);
  };
}
