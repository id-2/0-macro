import { type Accessor, createSignal } from 'solid-js';
import type { ExtensionsSource } from '../context/extensions-context';
import type {
  ApplyOutcome,
  Change,
  ExtensionFailure,
  Plan,
} from '../core/types';

/** What the change dialog shows. One flow serves install, enable, update, rollback, disable and remove. */
export type ChangePhase =
  | { t: 'closed' }
  | { t: 'planning'; change: Change }
  | {
      t: 'review';
      change: Change;
      plan: Plan;
      /** The person ticked "I allow these permissions" for a widening plan. */
      consentGiven: boolean;
    }
  | { t: 'applying'; change: Change; plan: Plan }
  | { t: 'done'; change: Change; outcome: ApplyOutcome }
  | { t: 'failed'; change: Change; failure: ExtensionFailure }
  /** The apply answer was lost; the service may or may not have applied it. */
  | { t: 'unknown'; change: Change; plan: Plan };

export type ChangeFlow = {
  phase: Accessor<ChangePhase>;
  start(change: Change): Promise<void>;
  setConsent(given: boolean): void;
  /** Confirms the reviewed plan; refuses while a required consent is missing. */
  confirm(): Promise<void>;
  checkStatus(): Promise<void>;
  close(): void;
};

/** Whether the reviewed plan may be confirmed now. */
export function canConfirm(phase: ChangePhase): boolean {
  if (phase.t !== 'review') return false;
  if (phase.plan.effect.blockedBy.length > 0) return false;
  return phase.plan.consent === 'not_required' || phase.consentGiven;
}

/**
 * Plan, consent, apply. The plan comes from the service; consent is a stored
 * row bound to the plan digest, written only after the person ticks the box
 * and confirms. A lost apply answer becomes `unknown` with a status check,
 * never a silent retry.
 */
export function createChangeFlow(
  source: Pick<ExtensionsSource, 'plan' | 'consent' | 'apply' | 'operation'>,
  profileId: Accessor<string | undefined>
): ChangeFlow {
  const [phase, setPhase] = createSignal<ChangePhase>({ t: 'closed' });
  // A newer start or a close makes an older answer stale.
  let generation = 0;

  async function start(change: Change) {
    const profile = profileId();
    if (!profile) return;
    const mine = ++generation;
    setPhase({ t: 'planning', change });
    const plan = await source.plan(profile, [change]);
    if (mine !== generation) return;
    setPhase(
      plan.isErr()
        ? { t: 'failed', change, failure: plan.error }
        : { t: 'review', change, plan: plan.value, consentGiven: false }
    );
  }

  function setConsent(given: boolean) {
    const current = phase();
    if (current.t === 'review') setPhase({ ...current, consentGiven: given });
  }

  async function confirm() {
    const current = phase();
    if (current.t !== 'review' || !canConfirm(current)) return;
    const { change, plan } = current;
    const mine = ++generation;
    setPhase({ t: 'applying', change, plan });
    if (plan.consent === 'required') {
      const consent = await source.consent(plan);
      if (mine !== generation) return;
      if (consent.isErr()) {
        setPhase({ t: 'failed', change, failure: consent.error });
        return;
      }
    }
    const outcome = await source.apply(plan);
    if (mine !== generation) return;
    if (outcome.isOk()) {
      setPhase({ t: 'done', change, outcome: outcome.value });
      return;
    }
    setPhase(
      outcome.error.code === 'unreachable'
        ? { t: 'unknown', change, plan }
        : { t: 'failed', change, failure: outcome.error }
    );
  }

  async function checkStatus() {
    const current = phase();
    if (current.t !== 'unknown') return;
    const mine = ++generation;
    const outcome = await source.operation(current.plan);
    if (mine !== generation) return;
    if (outcome.isOk())
      setPhase({ t: 'done', change: current.change, outcome: outcome.value });
    // Still no answer: stay unknown, the person can check again.
    else if (outcome.error.code !== 'unreachable')
      setPhase({ t: 'failed', change: current.change, failure: outcome.error });
  }

  function close() {
    generation++;
    setPhase({ t: 'closed' });
  }

  return { phase, start, setConsent, confirm, checkStatus, close };
}
