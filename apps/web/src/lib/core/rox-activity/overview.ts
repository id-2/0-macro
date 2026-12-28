/** Order matches the 20-symbol design atlas. */
export const roxStages = [
  'idle',
  'listening',
  'queued',
  'thinking',
  'planning',
  'searching',
  'reading',
  'memory',
  'computing',
  'writing',
  'delegating',
  'parallel',
  'tool',
  'syncing',
  'verifying',
  'approval',
  'paused',
  'done',
  'error',
  'cancelled',
] as const;
export type RoxStage = (typeof roxStages)[number];

export type SessionStage = {
  id: string;
  stage: RoxStage;
  queued: boolean;
  changed: number;
};

/** Agent session ids, not individual frames, are the units counted here.
 * A pending follow-up must not replace the running turn in the same session.
 */
export function projectRoxActivity(
  sessions: readonly SessionStage[],
  listening: boolean,
  syncing: boolean,
  focus?: string,
  held = false
) {
  let active = 0;
  let approvals = 0;
  let errors = 0;
  let queued = 0;
  let paused = false;
  let work: RoxStage = 'idle';
  let latest: SessionStage | undefined;
  let selected: RoxStage | undefined;
  for (const item of sessions) {
    const stage = item.stage;
    if (stage === 'queued' || item.queued) queued++;
    if (item.id === focus) {
      selected =
        item.queued &&
        (stage === 'done' || stage === 'cancelled' || stage === 'idle')
          ? 'queued'
          : stage;
    }
    if (stage === 'approval') approvals++;
    else if (stage === 'error') errors++;
    else if (stage === 'paused') paused = true;
    else if (stage === 'done' || stage === 'cancelled') {
      if (!latest || latest.changed < item.changed) latest = item;
    } else if (stage !== 'idle' && stage !== 'queued') {
      active++;
      work = stage;
    }
  }
  function foreground(): RoxStage {
    if (listening) return 'listening';
    if (approvals) return 'approval';
    if (errors) return 'error';
    if (held) return 'paused';
    if (active > 1) return 'parallel';
    if (active) return work;
    if (queued) return 'queued';
    if (paused) return 'paused';
    if (syncing) return 'syncing';
    return latest?.stage ?? 'idle';
  }
  const stage = foreground();
  return { stage, active, approvals, errors, queued, selected };
}
