import { plainMessageLine } from '@core/util/plain-message-line';
import type { FoldedMessage } from '@service-agent-fold/generated/types';
import { lastTurnMessage } from '../../block-agent/state/control-message';

/** The most steps one tap may send on; a longer plan is read in the session. */
export const MAX_NEXT_STEPS = 10;
const MAX_STEPS_LENGTH = 2_000;
const MAX_SUMMARY_LENGTH = 400;

/** What a session's latest turn left for the person. */
export type SessionOutcome = {
  /**
   * `asks` waits on an answer only the session can take: a permission, a form
   * or a held tool call. `failed` ended without a reply.
   */
  kind: 'none' | 'working' | 'asks' | 'stopped' | 'failed' | 'finished';
  /**
   * The message it was read from, so an answer to it is never sent once the
   * session has moved on.
   */
  messageKey?: string;
  /** The agent's closing words, as plain text. */
  summary: string;
  /** The next steps the agent listed, as plain text and in its order. */
  nextSteps: readonly string[];
  /** The agent listed more than one tap may send. */
  tooManySteps: boolean;
};

const NEXT_STEPS_HEADING =
  /^(?:#{1,6}\s+)?(?:\*\*|__)?\s*(?:next steps?|what'?s next|what’s next|следующие шаги|следующий шаг|дальнейшие шаги|что дальше|дальше)\s*:?\s*(?:\*\*|__)?\s*:?\s*$/iu;
const LIST_ITEM = /^\s{0,3}(?:[-*+]|\d{1,2}[.)])\s+(?:\[[ xX]\]\s+)?(.+)$/;
const DONE_ITEM = /^\s{0,3}(?:[-*+]|\d{1,2}[.)])\s+\[[xX]\]\s+/;
const CONTINUATION = /^\s{2,}\S/;
const FENCE = /^\s*(?:```|~~~)/;

const clip = (text: string, length: number) =>
  text.length > length ? `${text.slice(0, length - 1).trimEnd()}…` : text;

/** Splits a reply into its prose and the list under its "Next steps". */
export function readNextSteps(markdown: string): {
  prose: string;
  steps: string[];
} {
  const lines = markdown.split('\n');
  let fenced = false;
  let heading = -1;
  // The last such heading counts: an earlier one is a plan already carried out.
  lines.forEach((line, index) => {
    if (FENCE.test(line)) fenced = !fenced;
    else if (!fenced && NEXT_STEPS_HEADING.test(line)) heading = index;
  });
  if (heading === -1) return { prose: markdown, steps: [] };

  const items: string[] = [];
  let done = false;
  let end = heading + 1;
  for (; end < lines.length; end++) {
    const line = lines[end]!;
    if (!line.trim()) continue;
    const item = LIST_ITEM.exec(line);
    if (item) {
      done = DONE_ITEM.test(line);
      if (!done) items.push(item[1]!);
    } else if (CONTINUATION.test(line) && (items.length > 0 || done)) {
      if (!done) items[items.length - 1] += `\n${line.trim()}`;
    } else break;
  }
  const steps = items.map(plainMessageLine).filter(Boolean);
  if (steps.length === 0) return { prose: markdown, steps };
  return {
    prose: [...lines.slice(0, heading), ...lines.slice(end)].join('\n'),
    steps,
  };
}

/** What the agent said after its last tool call: its report, not its asides. */
function closingText(message: FoldedMessage): string {
  let text: string[] = [];
  for (const part of message.parts) {
    if (part.kind === 'text') text.push(part.text);
    else if (part.kind === 'tool_use') text = [];
  }
  return text.join('\n\n');
}

function asksForAnswer(message: FoldedMessage): boolean {
  return message.parts.some(
    (part) =>
      ((part.kind === 'permission' || part.kind === 'elicitation') &&
        part.outcome.kind === 'pending') ||
      (part.kind === 'tool_approval' && part.status === 'pending')
  );
}

const nothing = (
  kind: SessionOutcome['kind'],
  messageKey?: string
): SessionOutcome => ({
  kind,
  messageKey,
  summary: '',
  nextSteps: [],
  tooManySteps: false,
});

/** Reads a session's outcome off its history. */
export function sessionOutcome(
  messages: readonly FoldedMessage[]
): SessionOutcome {
  const last = lastTurnMessage(messages);
  if (!last) return nothing('none');
  if (last.author.kind === 'user') return nothing('working', last.key);

  const { prose, steps } = readNextSteps(closingText(last));
  const summary = clip(plainMessageLine(prose), MAX_SUMMARY_LENGTH);
  if (asksForAnswer(last)) return { ...nothing('asks', last.key), summary };
  if (!last.stop) return nothing('working', last.key);
  if (last.stop.kind === 'failed')
    return { ...nothing('failed', last.key), summary };
  // Steps of a reply that was cut short may be cut short themselves.
  if (last.stop.kind !== 'end_turn')
    return { ...nothing('stopped', last.key), summary };

  const tooManySteps =
    steps.length > MAX_NEXT_STEPS || steps.join('\n').length > MAX_STEPS_LENGTH;
  return {
    kind: 'finished',
    messageKey: last.key,
    summary,
    nextSteps: steps.slice(0, MAX_NEXT_STEPS),
    tooManySteps,
  };
}

/** Whether a session can take a new prompt about this outcome. */
export const canAnswer = (outcome: SessionOutcome): boolean =>
  outcome.kind === 'finished' ||
  outcome.kind === 'stopped' ||
  outcome.kind === 'failed';

/** The steps as the numbered list the agent is sent, exactly those shown. */
export const stepList = (steps: readonly string[]): string =>
  steps.map((step, index) => `${index + 1}. ${step}`).join('\n');
