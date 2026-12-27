import { z } from 'zod';
import type { Operation } from './catalog';

export type Effect = {
  kind:
    | 'access.cancelRequest'
    | 'access.readDirect'
    | 'access.readPermission'
    | 'access.readRequests'
    | 'access.readSharing'
    | 'access.readTeamShare'
    | 'access.request'
    | 'access.revokeDirect'
    | 'access.setDirect'
    | 'agent.list'
    | 'agent.readSettings'
    | 'calendar.readBookingSettings'
    | 'call.readActive'
    | 'call.readMeetingLinks'
    | 'channel.readLabels'
    | 'comment.publish'
    | 'company.readContacts'
    | 'contact.readPhones'
    | 'crm.readEmailPrivacy'
    | 'crm.readSettings'
    | 'database.list'
    | 'database.readColumnCasts'
    | 'database.readRowHistory'
    | 'database.readViewPositions'
    | 'document.copy'
    | 'document.download'
    | 'document.lookupByTeamSlug'
    | 'document.purge'
    | 'document.read'
    | 'document.readAnchors'
    | 'document.readSkillDescription'
    | 'document.replaceContent'
    | 'document.restore'
    | 'document.save'
    | 'document.shareWithChannel'
    | 'document.trash'
    | 'email.readFilters'
    | 'email.readInvitations'
    | 'email.readOperationStatus'
    | 'email.readReceipts'
    | 'email.readSettings'
    | 'email.send'
    | 'externalChat.readAttachments'
    | 'externalChat.readDelivery'
    | 'harness.list'
    | 'initiative.list'
    | 'initiative.readDescription'
    | 'message.publish'
    | 'notification.readSettings'
    | 'routine.readHistory'
    | 'routine.readLimits'
    | 'routine.readTemplate'
    | 'session.readAutoArchive'
    | 'session.readPreferences'
    | 'session.readPullRequests'
    | 'session.readQueue'
    | 'spreadsheet.calculate'
    | 'spreadsheet.read'
    | 'task.readBranchName'
    | 'task.readPullRequests'
    | 'team.invite'
    | 'team.read'
    | 'time.readTimer'
    | 'user.readSelf';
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
  accessLevel: z.enum(['view', 'comment', 'edit']).nullable().optional(),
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
// Require confirmation for contact details, pending prompts, file links,
// meeting invitation tokens, mail filters or email rules, tracking or
// invitations and historical values even on read routes.
const DECISIONS = {
  'access.cancelRequest': 'confirm',
  'access.readDirect': 'allow',
  'access.readPermission': 'allow',
  'access.readRequests': 'allow',
  'access.readSharing': 'allow',
  'access.readTeamShare': 'allow',
  'access.request': 'confirm',
  'access.revokeDirect': 'confirm',
  'access.setDirect': 'confirm',
  'agent.list': 'allow',
  'agent.readSettings': 'allow',
  'calendar.readBookingSettings': 'allow',
  'call.readActive': 'allow',
  'call.readMeetingLinks': 'confirm',
  'channel.readLabels': 'allow',
  'comment.publish': 'confirm',
  'company.readContacts': 'confirm',
  'contact.readPhones': 'confirm',
  'crm.readEmailPrivacy': 'confirm',
  'crm.readSettings': 'allow',
  'database.list': 'allow',
  'database.readColumnCasts': 'allow',
  'database.readRowHistory': 'confirm',
  'database.readViewPositions': 'allow',
  'document.copy': 'confirm',
  'document.download': 'confirm',
  'document.lookupByTeamSlug': 'allow',
  'document.purge': 'confirm',
  'document.read': 'allow',
  'document.readAnchors': 'allow',
  'document.readSkillDescription': 'allow',
  'document.replaceContent': 'confirm',
  'document.restore': 'allow',
  'document.save': 'confirm',
  'document.shareWithChannel': 'confirm',
  'document.trash': 'allow',
  'email.readFilters': 'confirm',
  'email.readInvitations': 'confirm',
  'email.readOperationStatus': 'allow',
  'email.readReceipts': 'confirm',
  'email.readSettings': 'allow',
  'email.send': 'confirm',
  'externalChat.readAttachments': 'confirm',
  'externalChat.readDelivery': 'allow',
  'harness.list': 'allow',
  'initiative.list': 'allow',
  'initiative.readDescription': 'allow',
  'message.publish': 'confirm',
  'notification.readSettings': 'allow',
  'routine.readHistory': 'confirm',
  'routine.readLimits': 'allow',
  'routine.readTemplate': 'allow',
  'session.readAutoArchive': 'allow',
  'session.readPreferences': 'allow',
  'session.readPullRequests': 'allow',
  'session.readQueue': 'confirm',
  'spreadsheet.calculate': 'allow',
  'spreadsheet.read': 'allow',
  'task.readBranchName': 'allow',
  'task.readPullRequests': 'allow',
  'team.invite': 'confirm',
  'team.read': 'allow',
  'time.readTimer': 'allow',
  'user.readSelf': 'allow',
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
  record: (assessment: PolicyAssessment) => void | Promise<void>,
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
  record?: (assessment: PolicyAssessment) => void | Promise<void>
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
