import { createSignal } from 'solid-js';
import type { BotSource, Outcome } from '../context/bot-profile-context';

/** The server did what it was asked but couldn't finish the rest. */
const UNFINISHED = 503;

/** Runs one change at a time; a second press while it runs does nothing. */
export function createChange() {
  const [pending, setPending] = createSignal(false);

  const run = async (
    change: () => Promise<Outcome>
  ): Promise<Outcome | undefined> => {
    if (pending()) return undefined;
    setPending(true);
    try {
      return await change();
    } finally {
      setPending(false);
    }
  };

  return { pending, run };
}

export type PauseFailure = 'pauseFailed' | 'resumeFailed';

/**
 * Pausing and resuming. Either can take effect and still leave something to
 * stop or restart; `unfinished` says which to repeat.
 */
export function createPauseControl(
  source: Pick<BotSource, 'pause' | 'resume'>,
  onFailure: (failure: PauseFailure) => void
) {
  const change = createChange();
  const [unfinished, setUnfinished] = createSignal<'pause' | 'resume'>();

  const apply = async (action: 'pause' | 'resume') => {
    const outcome = await change.run(source[action]);
    if (!outcome) return;
    if (outcome.ok) {
      setUnfinished(undefined);
      return;
    }
    if (outcome.status === UNFINISHED) {
      setUnfinished(action);
      return;
    }
    onFailure(action === 'pause' ? 'pauseFailed' : 'resumeFailed');
  };

  return {
    pending: change.pending,
    unfinished,
    pause: () => apply('pause'),
    resume: () => apply('resume'),
  };
}

export type PauseControl = ReturnType<typeof createPauseControl>;

export type DeletionState =
  | { phase: 'none' }
  /** `unfinished`: the bot is gone, but not everything it kept. */
  | { phase: 'deleting' | 'unfinished'; name: string };

/**
 * Deleting the bot. The bot leaves the app's lists as soon as the server
 * stops it, so this keeps its name for what the profile still has to say.
 */
export function createDeletion(
  source: Pick<BotSource, 'remove'>,
  callbacks: { onDeleted(name: string): void; onFailure(): void }
) {
  const [state, setState] = createSignal<DeletionState>({ phase: 'none' });

  const start = async (name: string) => {
    const before = state();
    if (before.phase === 'deleting') return;

    setState({ phase: 'deleting', name });
    const outcome = await source.remove();
    // Not found: an earlier attempt already deleted it.
    if (outcome.ok || outcome.status === 404) {
      callbacks.onDeleted(name);
      return;
    }
    if (outcome.status === UNFINISHED) {
      setState({ phase: 'unfinished', name });
      return;
    }
    setState(before);
    callbacks.onFailure();
  };

  return { state, start };
}

export type Deletion = ReturnType<typeof createDeletion>;
