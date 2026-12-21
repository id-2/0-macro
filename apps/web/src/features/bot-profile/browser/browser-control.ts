import { createEffect, createSignal, on } from 'solid-js';
import type { BrowserSource, Outcome } from '../context/bot-profile-context';
import { createChange } from '../primitives/lifecycle';
import type { AnsweredRequest, HandBack } from './browser';

type Action = 'take' | 'handBack' | 'cancel';
/** `page`: handed back on a page that isn't on the bot's list. */
export type ControlProblem = Action | 'page';

const CONFLICT = 409;

/**
 * Who holds a bot's browser, and taking and giving it back. One per place that
 * shows the browser: its card and its full-size view say the same.
 */
export function createBrowserControl(source: BrowserSource) {
  const change = createChange();
  const [problem, setProblem] = createSignal<ControlProblem>();
  const [lost, setLost] = createSignal(false);
  const [answered, setAnswered] = createSignal<AnsweredRequest>();
  // The server took it back, even if the browser could not be read again since:
  // a screen that can type must not outlive control.
  const [returned, setReturned] = createSignal(false);
  let released = false;

  const session = () => source.browser.data()?.session ?? undefined;

  // The server takes control back by itself after its limits.
  createEffect(
    on(
      () => session()?.state,
      (state, before) => {
        if (state === 'taken') {
          if (before === 'taken') return;
          released = false;
          setReturned(false);
          setLost(false);
        } else if (before === 'taken' && state && !released) setLost(true);
      }
    )
  );

  const run = async (
    action: Action,
    send: (sessionId: string) => Promise<Outcome>
  ): Promise<boolean> => {
    const id = session()?.id;
    if (!id) return false;
    setProblem(undefined);
    const outcome = await change.run(() => send(id));
    if (!outcome) return false;
    if (outcome.ok) return true;
    // Read again since: a browser that is gone has nothing left to give back.
    if (action !== 'take' && source.browser.data() && session()?.id !== id)
      return true;
    const offList = action === 'handBack' && outcome.status === CONFLICT;
    setProblem(offList ? 'page' : action);
    return false;
  };

  const giveBack = async (action: Action, as: HandBack) => {
    if (change.pending()) return false;
    const request = session()?.request;
    released = true;
    // Before the answer, which is read together with the browser's new state.
    if (request) setAnswered({ id: request.id, as });
    const done = await run(action, (id) => source.handBack(id, as));
    if (done) setReturned(true);
    else {
      released = false;
      setAnswered(undefined);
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
    /** What the last press could not do. */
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
  };
}

export type BrowserControl = ReturnType<typeof createBrowserControl>;
