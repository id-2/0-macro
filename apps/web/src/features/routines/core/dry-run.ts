import type { ScheduleDraft } from './draft';

/** Something a trial would have done outside Rox. */
export type DraftedAction = {
  /** The type of action; absent for one no type names. */
  type?: string;
  /** What it would do, in one line. */
  summary: string;
  /** What to say of it besides its type and recipients: what it does when that
   *  is narrower, the connected app's tool it uses, and what it is about. */
  about?: { special?: string; tool?: string; subject?: string };
  recipients: readonly string[];
  /** What it would have sent, as words where it has any. */
  text?: string;
  /** All of it, for a draft without words of its own. */
  details?: string;
};

/** A bot's routine's latest trial. */
export type DryRun = {
  /** The run, which is also its agent session's id. */
  runId: string;
  state: 'running' | 'finished' | 'failed';
  /** An agent's trial shows what would happen, and unlocks nothing. */
  byPerson: boolean;
  /** Whether it tried out what the routine does now. */
  current: boolean;
  drafts: readonly DraftedAction[];
};

/** What a trial says about the routine as it is now. */
export type DryRunOutcome =
  | 'running'
  | 'failed'
  /** The routine does something else since. */
  | 'outdated'
  /** It ended well, and its owner still has to try the routine themselves. */
  | 'agents'
  | 'ready';

export function dryRunOutcome(run: DryRun): DryRunOutcome {
  if (run.state === 'running') return 'running';
  if (!run.current) return 'outdated';
  if (run.state === 'failed') return 'failed';
  return run.byPerson ? 'ready' : 'agents';
}

/** Whether what the trial drafted is what the routine would do now. */
export function showsDrafts(run: DryRun): boolean {
  const outcome = dryRunOutcome(run);
  return outcome === 'ready' || outcome === 'agents';
}

/** One type of action a trial drafted, with everyone it would reach. */
export type DraftedKind = {
  type?: string;
  recipients: string[];
  /** The websites it opens, once told apart from whom it reaches. */
  sites?: string[];
};

/**
 * The agents a routine asks beside other work: code, a model, another agent or
 * sub-routines. Such a routine belongs to no bot, so it has no trial. Empty
 * for every other routine.
 */
export function agentsBesideOtherWork(
  draft: Pick<ScheduleDraft, 'steps' | 'subRoutines'> | undefined
): string[] {
  const steps = draft?.steps ?? [];
  const nested = (draft?.subRoutines ?? []).flatMap((one) => one.steps);
  const asked = [
    ...steps.map((step) =>
      step.kind === 'agent' && step.target.kind === 'agent'
        ? step.target.agentId
        : undefined
    ),
    ...nested.map((step) =>
      step.type === 'agent' ? step.agent?.bot_id : undefined
    ),
  ];
  const agents = [...new Set(asked.filter((id) => id !== undefined))];
  const alone =
    !draft?.subRoutines?.length &&
    agents.length === 1 &&
    asked.every((id) => id !== undefined);
  return alone ? [] : agents;
}

/** The types of action among `drafts`, each once, in the order they came. */
export function draftedKinds(drafts: readonly DraftedAction[]): DraftedKind[] {
  const kinds: DraftedKind[] = [];
  for (const { type, recipients } of drafts) {
    let kind = kinds.find((one) => one.type === type);
    if (!kind) {
      kind = { type, recipients: [] };
      kinds.push(kind);
    }
    for (const recipient of recipients)
      if (!kind.recipients.includes(recipient)) kind.recipients.push(recipient);
  }
  return kinds;
}

/** Where the words of an email, message or event are, most telling first. */
const TEXT_FIELDS = ['text', 'body', 'bodyText', 'content', 'markdown', 'html'];

/**
 * The words in what a trial would have sent: a tool's arguments, or a
 * request whose body holds them, perhaps under its message.
 */
export function draftText(content: unknown): string | undefined {
  if (typeof content !== 'object' || content === null) return undefined;
  const fields = new Map<string, unknown>(Object.entries(content));
  for (const nested of [fields.get('message'), fields.get('body')]) {
    const text = draftText(nested);
    if (text) return text;
  }
  for (const field of TEXT_FIELDS) {
    const value = fields.get(field);
    if (typeof value === 'string' && value.trim()) return value;
  }
  return undefined;
}
