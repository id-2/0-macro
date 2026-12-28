import type { FoldedMessage } from '@service-agent-fold/generated/types';
import { type Accessor, createMemo, createSignal, onCleanup } from 'solid-js';

type Plan = { viewer: string; session: string; percent: number };
const [readers, setReaders] = createSignal<Accessor<Plan | undefined>[]>([]);

// Each open transcript owns its reader. Releasing one split must not remove
// another split's view of the same session. Never inspect older turns.
export function trackDesktopPlan(
  userId: Accessor<string | undefined>,
  sessionId: Accessor<string | undefined>,
  current: Accessor<FoldedMessage | undefined>
) {
  const read = createMemo(() => {
    const viewer = userId();
    const session = sessionId();
    const message = current();
    if (
      !viewer ||
      !session ||
      message?.agentSessionId !== session ||
      message.author.kind !== 'agent' ||
      message.pending ||
      message.stop !== null
    )
      return;
    const entries = message.parts.findLast(
      (part) => part.kind === 'plan'
    )?.entries;
    if (!entries?.length) return;
    const done = entries.filter((entry) => entry.status === 'completed').length;
    return {
      viewer,
      session,
      percent: Math.floor((100 * done) / entries.length),
    };
  });
  setReaders((list) => [...list, read]);
  onCleanup(() => setReaders((list) => list.filter((entry) => entry !== read)));
}

export function desktopPlans(viewer: string) {
  const plans = new Map<string, number>();
  for (const read of readers()) {
    const plan = read();
    if (plan?.viewer === viewer) plans.set(plan.session, plan.percent);
  }
  return plans;
}
