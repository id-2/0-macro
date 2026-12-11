import { createContext, createSignal, useContext } from 'solid-js';

/** What a `choice` widget sends: its id and the picked option values. */
export type ChoiceAnswer = { choiceId: string; values: string[] };

/** Where a card's one answer stands. */
export type ChoiceAnswerState = 'idle' | 'sending' | 'sent' | 'failed';

/**
 * The answer path of a card that can take an answer. Only the extension host
 * provides one, around a card of a package that declares an `answerSchema`.
 * Without a provider a `choice` renders read-only: a view presented elsewhere
 * cannot send anything.
 */
export type ChoiceAnswerPath = {
  state: () => ChoiceAnswerState;
  /** Error code of the last failed send, such as `too_late`. */
  errorCode: () => string | undefined;
  send: (answer: ChoiceAnswer) => void;
};

export const ChoiceAnswerContext = createContext<ChoiceAnswerPath>();

export function useChoiceAnswer(): ChoiceAnswerPath | undefined {
  return useContext(ChoiceAnswerContext);
}

/**
 * One answer per card: the first `send` calls `deliver`; every later one,
 * while sending or after success, does nothing. A failure allows a retry,
 * except `too_late`, which ends the card; `idempotency_key_reused` means the
 * answer is already on the server and counts as sent. The host's action id
 * already makes a repeated delivery a no-op on the server; this keeps the
 * second click from leaving the tab at all.
 */
export function createChoiceAnswerPath(
  deliver: (answer: ChoiceAnswer) => Promise<void>,
  initial: ChoiceAnswerState = 'idle'
): ChoiceAnswerPath {
  const [state, setState] = createSignal<ChoiceAnswerState>(initial);
  const [errorCode, setErrorCode] = createSignal<string>();
  let final = initial === 'sent';
  const send = (answer: ChoiceAnswer) => {
    if (final || state() === 'sending') return;
    setState('sending');
    deliver(answer).then(
      () => {
        final = true;
        setState('sent');
      },
      (error: unknown) => {
        const code =
          typeof error === 'object' && error !== null && 'code' in error
            ? String((error as { code: unknown }).code)
            : 'host_unavailable';
        if (code === 'idempotency_key_reused') {
          // The server already holds this card's answer.
          final = true;
          setState('sent');
          return;
        }
        final = code === 'too_late';
        setErrorCode(code);
        setState('failed');
      }
    );
  };
  return { state, errorCode, send };
}
