import { formatLocale, t } from '@app/lib/i18n';
import type {
  RoutineStep,
  RoutineTask,
} from '@service-scheduled-action/generated/schemas';
import { match } from 'ts-pattern';
import { z } from 'zod';
import { type Knob, knobFromWire, knobSchema, knobToWire } from './knobs';
import {
  draftTargetSchema,
  type RoutineTarget,
  routineTargetSchema,
} from './routine-target';
import type { RoutineTriggerDraft } from './routine-triggers';

/** TypeScript against Macro's SDK, written by the AI that built the routine. */
export type CodeStepDraft = {
  id: string;
  kind: 'code';
  /** Names the output for later steps. */
  output?: string;
  title: string;
  summary: string;
  source: string;
  /** Values its owner changes without new code. */
  knobs: Knob[];
  /** What it does, with `{name}` / `{?name}` where its knobs show. */
  sentence?: string;
  /** Type-checker problems found while drafting, until AI fixes them. Never saved. */
  problems?: string[];
};
export type AgentStepDraft = {
  id: string;
  kind: 'agent';
  target: RoutineTarget;
  instructions: string;
  /** Extension tools the step may call, kept as stored so an edit doesn't drop them. */
  tools?: string[];
};
export type StepDraft = AgentStepDraft | CodeStepDraft;

/** Extension tools one Ask AI step may name, as the server allows. */
export const MAX_STEP_TOOLS = 16;

/** A stored agent step's extension tools, newer than the generated client. */
type WireStepTools = { tools?: string[] };

/** What AI may make a step: code written once, or Ask AI each run. */
export type StepKind = StepDraft['kind'];

/** The routine a step is added to or changed in. */
export type RoutineSoFar = {
  triggers: RoutineTriggerDraft[];
  steps: StepDraft[];
};

/** A step drafted to add at the end, and why it is code or Ask AI. */
export type AddedStep = { step: StepDraft; reason: string };

/** Bounds the scheduler enforces; mirrored for immediate feedback. */
export const STEP_LIMITS = {
  steps: 40,
  /** Characters in an agent step's instructions. */
  instructions: 20_000,
  /** Characters in a code step's title. */
  codeTitle: 80,
  /** Bytes of a code step's source. */
  sourceBytes: 64 * 1024,
} as const;

/** Editor state, as saved with unsent composer drafts. */
export const stepDraftSchema = z.discriminatedUnion('kind', [
  z.object({
    id: z.string(),
    kind: z.literal('code'),
    output: z.string().optional(),
    title: z.string(),
    summary: z.string(),
    source: z.string(),
    // Drafts saved before steps had knobs have none.
    knobs: z.array(knobSchema).default([]),
    sentence: z.string().optional(),
    problems: z.array(z.string()).optional(),
  }),
  z.object({
    id: z.string(),
    kind: z.literal('agent'),
    target: draftTargetSchema,
    instructions: z.string(),
    tools: z.array(z.string()).optional(),
  }),
]) satisfies z.ZodType<StepDraft>;

export function newStepId(): string {
  return crypto.randomUUID();
}

export function agentStep(
  target: RoutineTarget,
  instructions = ''
): AgentStepDraft {
  return { id: newStepId(), kind: 'agent', target, instructions };
}

function targetFromWire(
  step: Extract<RoutineStep, { type: 'agent' }>
): RoutineTarget | undefined {
  if (step.agent)
    return step.model != null
      ? { kind: 'agent', agentId: step.agent.bot_id, modelOverride: step.model }
      : { kind: 'agent', agentId: step.agent.bot_id };
  return step.model != null ? { kind: 'model', model: step.model } : undefined;
}

/** Stored steps for the editor; undefined when an agent step has no target. */
export function stepsFromWire(steps: RoutineStep[]): StepDraft[] | undefined {
  const drafts: StepDraft[] = [];
  for (const step of steps) {
    const draft = match(step)
      .returnType<StepDraft | undefined>()
      .with({ type: 'agent' }, (step) => {
        const target = targetFromWire(step);
        const tools = (step as WireStepTools).tools;
        return (
          target && {
            ...agentStep(target, step.instructions),
            ...(tools?.length ? { tools } : {}),
          }
        );
      })
      .with({ type: 'code' }, (step) => ({
        id: newStepId(),
        kind: 'code',
        output: step.id ?? undefined,
        title: step.title,
        summary: step.summary ?? '',
        source: step.source,
        knobs: (step.knobs ?? []).map(knobFromWire),
        ...(step.sentence ? { sentence: step.sentence } : {}),
      }))
      .exhaustive();
    if (!draft) return undefined;
    drafts.push(draft);
  }
  return drafts;
}

/** A stored program's steps; undefined for a single agent task. */
export function programSteps(task: RoutineTask): StepDraft[] | undefined {
  return 'steps' in task ? stepsFromWire(task.steps) : undefined;
}

function targetToWire(target: RoutineTarget) {
  return target.kind === 'model'
    ? { model: target.model }
    : {
        agent: { bot_id: target.agentId },
        ...(target.modelOverride === undefined
          ? {}
          : { model: target.modelOverride }),
      };
}

export function stepsToWire(steps: StepDraft[]): RoutineStep[] {
  return steps.map((step) =>
    match(step)
      .returnType<RoutineStep>()
      .with({ kind: 'agent' }, (step) => ({
        type: 'agent',
        ...targetToWire(routineTargetSchema.parse(step.target)),
        instructions: step.instructions.trim(),
        ...(step.tools?.length ? { tools: step.tools } : {}),
      }))
      .with({ kind: 'code' }, (step) => ({
        type: 'code',
        ...(step.output ? { id: step.output } : {}),
        title: step.title.trim(),
        ...(step.summary.trim() ? { summary: step.summary.trim() } : {}),
        source: step.source,
        ...(step.knobs.length ? { knobs: step.knobs.map(knobToWire) } : {}),
        ...(step.sentence?.trim() ? { sentence: step.sentence } : {}),
      }))
      .exhaustive()
  );
}

/** The code steps, in program order. */
export function codeSteps(steps: StepDraft[]): CodeStepDraft[] {
  return steps.filter((step): step is CodeStepDraft => step.kind === 'code');
}

/** Whether a stored task's code steps name a picked item, which can be deleted later. */
export function picksItems(task: RoutineTask): boolean {
  return codeSteps(programSteps(task) ?? []).some((step) =>
    step.knobs.some((knob) => knob.type === 'entity' && knob.value !== null)
  );
}

/** Output ids: a lowercase letter, then up to 31 lowercase letters, digits or `_`. */
const OUTPUT_ID = /^[a-z][a-z0-9_]{0,31}$/;

/**
 * An unused output id from `name`, as saving derives one; mirrors
 * `RoutineProgram::assign_step_ids` in `crates/ai/routines/routine_program`.
 */
function outputId(name: string, taken: Set<string>): string {
  let slug = '';
  // `HasRead` → `has_read`: a capital after a lowercase letter starts a word.
  let previousLower = false;
  for (const c of name) {
    if (/^[A-Za-z0-9]$/.test(c)) {
      if (/[A-Z]/.test(c) && previousLower && !slug.endsWith('_')) slug += '_';
      previousLower = /[a-z0-9]/.test(c);
      slug += c.toLowerCase();
    } else {
      previousLower = false;
      if (slug && !slug.endsWith('_')) slug += '_';
    }
  }
  let base = slug.replace(/^_+|_+$/g, '');
  if (!/^[a-z]/.test(base)) base = `step_${base}`;
  // Room for a `_N` suffix; a long name ends on a word.
  if (base.length > 28) {
    const at = base.slice(0, 28).lastIndexOf('_');
    base = base.slice(0, at >= 8 ? at : 28);
  }
  base = base.replace(/_+$/, '');
  for (let number = 1; ; number++) {
    const suffix = number === 1 ? '' : `_${number}`;
    const candidate = suffix
      ? `${base.slice(0, 32 - suffix.length).replace(/_+$/, '')}${suffix}`
      : base;
    if (!taken.has(candidate) && OUTPUT_ID.test(candidate)) {
      taken.add(candidate);
      return candidate;
    }
  }
}

/**
 * Every code step with its output named, as saving names it: from its title,
 * unique in the routine. Names already given stay.
 */
export function withNamedOutputs(steps: StepDraft[]): StepDraft[] {
  const taken = new Set(
    codeSteps(steps).flatMap((step) => (step.output ? [step.output] : []))
  );
  return steps.map((step) =>
    step.kind === 'code' && !step.output
      ? { ...step, output: outputId(step.title, taken) }
      : step
  );
}

/**
 * The output ids saving gave code steps that were sent without one, by each
 * sent step's editor id. `saved` is the same steps as the scheduler stored
 * them; a different shape matches nothing.
 */
export function assignedOutputs(
  sent: StepDraft[],
  saved: StepDraft[]
): Map<string, string> {
  const outputs = new Map<string, string>();
  if (sent.length !== saved.length) return outputs;
  sent.forEach((step, index) => {
    const stored = saved[index];
    if (
      step.kind === 'code' &&
      stored?.kind === 'code' &&
      !step.output &&
      stored.output
    )
      outputs.set(step.id, stored.output);
  });
  return outputs;
}

/** `steps` with the output ids saving gave them, so later saves keep them. */
export function withAssignedOutputs(
  steps: StepDraft[],
  outputs: ReadonlyMap<string, string>
): StepDraft[] {
  if (!outputs.size) return steps;
  return steps.map((step) => {
    const output = outputs.get(step.id);
    return output && step.kind === 'code' && !step.output
      ? { ...step, output }
      : step;
  });
}

/** The same steps, with `update` applied to the step whose id is `id`. */
export function updateStep(
  steps: StepDraft[],
  id: string,
  update: (step: StepDraft) => StepDraft
): StepDraft[] {
  return steps.map((step) => (step.id === id ? update(step) : step));
}

/** Every agent step, in program order. */
export function agentSteps(steps: StepDraft[]): AgentStepDraft[] {
  return steps.filter((step): step is AgentStepDraft => step.kind === 'agent');
}

/** The routine's agent step, for list labels and "Copy prompt". */
export function firstAgent(steps: StepDraft[]): AgentStepDraft | undefined {
  return agentSteps(steps)[0];
}

export function validateSteps(steps: StepDraft[]): string | null {
  if (!steps.length) return t('routinesUi.addAStepToTellThisRoutine');
  if (steps.length > STEP_LIMITS.steps)
    return t('routinesUi.aRoutineCanHaveAtMostMax', { max: STEP_LIMITS.steps });
  if (agentSteps(steps).length > 1)
    return t('routinesUi.aRoutineCanHandOffToOne');
  const outputs = new Set<string>();
  for (const step of steps) {
    const error = match(step)
      .returnType<string | null>()
      .with({ kind: 'agent' }, (step) => {
        if (!step.instructions.trim())
          return t('routinesUi.tellTheAgentWhatToDo');
        if ([...step.instructions].length > STEP_LIMITS.instructions)
          return t('routinesUi.keepTheAgentSInstructionsUnderMax', {
            max: STEP_LIMITS.instructions.toLocaleString(formatLocale()),
          });
        return routineTargetSchema.safeParse(step.target).success
          ? null
          : t('routinesUi.chooseAValidModelOrAgent');
      })
      .with({ kind: 'code' }, (step) => {
        const title = step.title.trim();
        if (!title || [...title].length > STEP_LIMITS.codeTitle)
          return t('routinesUi.giveEachCodeStepAShortTitle');
        const bytes = new TextEncoder().encode(step.source).length;
        if (!step.source.trim() || bytes > STEP_LIMITS.sourceBytes)
          return t('routinesUi.aCodeStepSCodeIsEmpty');
        if (step.problems?.length)
          return t('routinesUi.titleDoesnTTypeCheckYetDraft', { title });
        if (step.output) {
          if (outputs.has(step.output))
            return t('routinesUi.twoStepsNameTheirOutputTheSame');
          outputs.add(step.output);
        }
        return null;
      })
      .exhaustive();
    if (error) return error;
  }
  return null;
}
