import { createEffect, createSignal, on } from 'solid-js';
import type { BrowserSource, Outcome } from '../context/bot-profile-context';
import { createChange } from '../primitives/lifecycle';
import type { AnsweredRequest, HandBack } from './browser';

type Action = 'take' | 'handBack' | 'cancel' | 'close';
/** `page`: handed back on a page that isn't on the bot's list. */
export type ControlProblem = Action | 'page';

const NOT_FOUND = 404;
const CONFLICT = 409;

/**
 * Who holds a bot's browser, and taking, giving back and closing it. One per
 * place that shows the browser: its card and its full-size view say the same.
 */
export function createBrowserControl(source: BrowserSource) {
  const change = createChange();
  const [failed, setFailed] = createSignal<ControlProblem>();
  const [lost, setLost] = createSignal(false);
  const [answered, setAnswered] = createSignal<AnsweredRequest>();
  // The server took it back, even if the browser could not be read again since:
  // a screen that can type must not outlive control.
  const [returned, setReturned] = createSignal(false);
  // The same for a browser that was closed here.
  const [closedId, setClosedId] = createSignal<string>();
  let released = false;

  const session = () => {
    const current = source.browser.data()?.session ?? undefined;
    return current?.id === closedId() ? undefined : current;
  };

  // The server takes control back by itself after its limits.
  createEffect(
    on(
      () => {
        const current = session();
        return current && { id: current.id, state: current.state };
      },
      (now, before) => {
        const heldId = before?.state === 'taken' ? before.id : undefined;
        if (now?.state === 'taken') {
          if (heldId === now.id) return;
          released = false;
          setReturned(false);
          setLost(false);
        } else if (heldId && heldId === now?.id && !released) setLost(true);
      }
    )
  );

  /** What the last press could not do, while there is still something to do. */
  const problem = (): ControlProblem | undefined => {
    const current = failed();
    const state = session()?.state;
    if (!current || !state) return undefined;
    // Control, or the request, ended by itself before the press arrived.
    if (current === 'handBack' || current === 'page')
      return state === 'taken' ? current : undefined;
    if (current === 'cancel' && state === 'working') return undefined;
    return current;
  };

  const run = async (
    action: Action,
    send: (sessionId: string) => Promise<Outcome>
  ): Promise<boolean> => {
    const id = session()?.id;
    if (!id) return false;
    setFailed(undefined);
    const outcome = await change.run(() => send(id));
    if (!outcome) return false;
    if (outcome.ok) return true;
    if (action === 'close' && outcome.status === NOT_FOUND) return true;
    // Read again since: a browser that is gone has nothing left to give back.
    if (action !== 'take' && source.browser.data() && session()?.id !== id)
      return true;
    const offList = action === 'handBack' && outcome.status === CONFLICT;
    setFailed(offList ? 'page' : action);
    return false;
  };

  const giveBack = async (action: Action, as: HandBack) => {
    if (change.pending()) return false;
    const before = session();
    released = true;
    // Before the answer, which is read together with the browser's new state.
    if (before?.request) setAnswered({ id: before.request.id, as });
    const wasHeld = before?.state === 'taken';
    const done = await run(action, (id) => source.handBack(id, as));
    if (done) setReturned(true);
    else {
      released = false;
      setAnswered(undefined);
      // Refused because control had already ended, which was read meanwhile.
      const state = session()?.state;
      if (wasHeld && state && state !== 'taken') setLost(true);
    }
    return done;
  };

  return {
    session,
    /** Whether control can be taken here: not without seeing the screen. */
    canTake: source.showsScreen,
    /** Whether the owner, who is the one looking, has the browser. */
    held: () => session()?.state === 'taken' && !returned(),
    pending: change.pending,
    problem,
    /** Whether control ended without the owner giving it back. */
    lost,
    answered,
    take: async () => {
      setLost(false);
      const taken = await run('take', (id) => source.take(id));
      if (taken) setReturned(false);
      return taken;
    },
    handBack: () => giveBack('handBack', 'done'),
    /** Turns the request down, or gives the browser back with nothing done. */
    cancel: () => giveBack('cancel', 'cancelled'),
    /** Closes the browser, whoever has it. */
    close: async () => {
      const id = session()?.id;
      const done = await run('close', (sessionId) => source.close(sessionId));
      if (done) setClosedId(id);
      return done;
    },
  };
}

export type BrowserControl = ReturnType<typeof createBrowserControl>;
