import type { HistoryRecord, HistoryStep } from './history';
import { type FlowBinding, runStepNodeId } from './routine-flow';

// Index only exact step paths for this schedule's selected run. If malformed
// records repeat a path, hide that path rather than displaying a guessed result.
export function stepsByNode(
  binding: FlowBinding,
  scheduleId: string,
  record?: HistoryRecord
) {
  const steps = new Map<string, HistoryStep>();
  const ambiguous = new Set<string>();
  if (record?.revision === undefined) return steps;
  for (const step of record.steps ?? []) {
    const id = runStepNodeId(
      binding,
      { scheduleId, revision: record.revision },
      step.path
    );
    if (!id || ambiguous.has(id)) continue;
    if (steps.has(id)) {
      steps.delete(id);
      ambiguous.add(id);
    } else steps.set(id, step);
  }
  return steps;
}
