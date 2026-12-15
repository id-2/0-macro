import { z } from 'zod';
import type { Operation } from './catalog';

export type Effect = {
  kind:
    | 'access.cancelRequest'
    | 'access.readDirect'
    | 'access.readRequests'
    | 'access.request'
    | 'access.revokeDirect'
    | 'access.setDirect'
    | 'comment.publish'
    | 'document.copy'
    | 'document.download'
    | 'document.purge'
    | 'document.read'
    | 'document.replaceContent'
    | 'document.restore'
    | 'document.save'
    | 'document.shareWithChannel'
    | 'document.trash'
    | 'email.send'
    | 'message.publish'
    | 'team.invite';
  when?:
    | 'opts.permanent = true'
    | 'opts.permanent absent or false'
    | 'accessLevel present'
    | 'accessLevel absent'
    | 'text is null';
  documentAccess?: 'owner' | 'view';
};

const deleteOptions = z.strictObject({
  opts: z.strictObject({ permanent: z.boolean().optional() }).optional(),
});
const grantOptions = z.strictObject({
  accessLevel: z.enum(['view', 'comment', 'edit']).optional(),
});

// The CLI accepts only these options. The SDK passes a projection of an
// already validated input, so no handle, recipient or content is recorded.
export function conditionFor(name: string, options: unknown) {
  let condition: Effect['when'];
  if (name === 'Document.delete') {
    condition = deleteOptions.parse(options).opts?.permanent
      ? 'opts.permanent = true'
      : 'opts.permanent absent or false';
  } else if (name.endsWith('.access.grant')) {
    condition = grantOptions.parse(options).accessLevel
      ? 'accessLevel present'
      : 'accessLevel absent';
  } else {
    throw new Error(`No option preview for ${name}`);
  }
  return condition;
}

// Exhaustive so that introducing an effect requires an explicit policy.
const DECISIONS = {
  'access.cancelRequest': 'confirm',
  'access.readDirect': 'allow',
  'access.readRequests': 'allow',
  'access.request': 'confirm',
  'access.revokeDirect': 'confirm',
  'access.setDirect': 'confirm',
  'comment.publish': 'confirm',
  'document.copy': 'confirm',
  'document.download': 'confirm',
  'document.purge': 'confirm',
  'document.read': 'allow',
  'document.replaceContent': 'confirm',
  'document.restore': 'allow',
  'document.save': 'confirm',
  'document.shareWithChannel': 'confirm',
  'document.trash': 'allow',
  'email.send': 'confirm',
  'message.publish': 'confirm',
  'team.invite': 'confirm',
} satisfies Record<Effect['kind'], 'allow' | 'confirm'>;

export type PolicyAssessment = {
  decision: 'allow' | 'confirm' | 'deny';
  reason: 'mapped' | 'conditional' | 'stale' | 'unmapped' | 'unsupported';
  effects: readonly Effect['kind'][];
};

/** Hypothetical decision only. With no options, include every possible branch. */
export function assessPolicy(
  operation: Pick<Operation, 'name' | 'shadowEffects'>,
  options?: unknown
): PolicyAssessment {
  const { name, shadowEffects } = operation;
  if (shadowEffects === undefined)
    return { decision: 'deny', reason: 'unmapped', effects: [] };
  if (shadowEffects === null)
    return { decision: 'deny', reason: 'stale', effects: [] };

  let effects = shadowEffects;
  let conditional = effects.some((effect) => effect.when);
  if (options !== undefined) {
    const condition = conditionFor(name, options);
    effects = effects.filter(
      (effect) => !effect.when || effect.when === condition
    );
    conditional = false;
  }
  if (!effects.length)
    return { decision: 'deny', reason: 'unsupported', effects: [] };

  // A null text response might trigger a download. The response is still
  // unknown at this point, so use the stricter of the possible actions.
  return {
    decision: effects.every((effect) => DECISIONS[effect.kind] === 'allow')
      ? 'allow'
      : 'confirm',
    reason: conditional ? 'conditional' : 'mapped',
    effects: effects.map((effect) => effect.kind),
  };
}

function assessInput(operation: Operation, input: unknown): PolicyAssessment {
  if (typeof input !== 'object' || input === null)
    return { decision: 'deny', reason: 'unsupported', effects: [] };
  if (operation.name === 'Document.delete')
    return assessPolicy(operation, {
      opts: 'opts' in input ? input.opts : undefined,
    });
  if (operation.name.endsWith('.access.grant'))
    return assessPolicy(operation, {
      accessLevel: 'accessLevel' in input ? input.accessLevel : undefined,
    });
  return assessPolicy(operation);
}

/** A broken rule or telemetry sink must never change or retry the SDK call. */
export async function observePolicy(
  operation: Operation,
  input: unknown,
  record: (assessment: PolicyAssessment) => void
) {
  let assessment: PolicyAssessment;
  try {
    assessment = assessInput(operation, input);
  } catch {
    // Some values accepted by the SDK (e.g. owner) lack a reviewed branch.
    assessment = { decision: 'deny', reason: 'unsupported', effects: [] };
  }
  try {
    await record(assessment);
  } catch {
    // Do not log observer errors: their messages may contain private data.
  }
}
