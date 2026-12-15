import { z } from 'zod';
import type { Operation } from './catalog';

export type Effect = {
  kind:
    | 'access.cancelRequest'
    | 'access.readPermission'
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
  'access.readPermission': 'allow',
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
  reason:
    | 'profile'
    | 'mapped'
    | 'conditional'
    | 'stale'
    | 'unmapped'
    | 'unsupported';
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

export type PolicyControl = {
  mode: 'shadow' | 'enforce';
  /** Trusted caller configuration. Empty lists grant nothing. */
  operations: readonly string[];
  /** Optional second allowlist to distinguish branches of one operation. */
  effects?: readonly string[];
  confirm?: (assessment: PolicyAssessment) => Promise<boolean>;
};

async function notify(
  record: (assessment: PolicyAssessment) => void,
  assessment: PolicyAssessment
) {
  try {
    // Observers can never change a decision, even by mutating their copy.
    await record({ ...assessment, effects: [...assessment.effects] });
  } catch {
    // Observer errors may contain private data.
  }
}

/** Check the parsed input before constructing handles or invoking SDK methods. */
export async function policyAllows(
  operation: Operation,
  input: unknown,
  control?: PolicyControl,
  record?: (assessment: PolicyAssessment) => void
) {
  let assessment: PolicyAssessment;
  try {
    assessment =
      control && !control.operations.includes(operation.name)
        ? { decision: 'deny', reason: 'profile', effects: [] }
        : assessInput(operation, input);
    const allowed = control?.effects;
    if (
      allowed &&
      assessment.effects.some((effect) => !allowed.includes(effect))
    )
      assessment = {
        decision: 'deny',
        reason: 'profile',
        effects: assessment.effects,
      };
  } catch {
    assessment = { decision: 'deny', reason: 'unsupported', effects: [] };
  }
  if (record) void notify(record, assessment);
  if (!control || control.mode === 'shadow') return true;
  if (control.mode !== 'enforce') return false;
  if (assessment.decision === 'allow') return true;
  if (assessment.decision !== 'confirm' || !control.confirm) return false;
  try {
    return (await control.confirm(assessment)) === true;
  } catch {
    return false;
  }
}
