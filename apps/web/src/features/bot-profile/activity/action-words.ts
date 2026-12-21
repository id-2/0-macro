import { t } from '@app/lib/i18n';
import fieldNames from '@app/lib/i18n/locales/en/action-fields';
import { type ActionDetails, isRoxRequest, reachOf } from '../core/activity';
import type { ActionType } from '../core/permissions';

/** An action the way the server keeps it. */
export type KeptAction = {
  /** Absent for an action of no known type. */
  actionType?: ActionType | null;
  /** The server's line, in the owner's language when it was written: shown
   *  only for an action nothing else tells of, and never read. */
  summary: string;
  details?: ActionDetails;
  recipients: readonly string[];
};

/** Actions narrower than their type. */
const SPECIAL = {
  open_page: 'botProfile.requestOpenPage',
  change_skill: 'botProfile.requestChangeSkill',
  start_agent: 'botProfile.requestOtherAgent',
} as const;

/** What an action does; undefined for one only its summary tells of. */
function knownTitle(
  action: Pick<KeptAction, 'actionType' | 'details'>
): string | undefined {
  const { special, tool } = action.details ?? {};
  if (special && Object.hasOwn(SPECIAL, special))
    return t(SPECIAL[special as keyof typeof SPECIAL]);
  if (tool) return `${t('botProfile.action_use_connected_app')}: ${tool}`;
  return action.actionType
    ? t(`botProfile.action_${action.actionType}`)
    : undefined;
}

/** What an action does, in the owner's language. */
export function actionTitle(
  action: Pick<KeptAction, 'actionType' | 'summary' | 'details'>
): string {
  return knownTitle(action) ?? action.summary;
}

/** An action in one line: what it does, to whom or where, and about what. */
export function actionLine(
  action: KeptAction,
  name: (recipient: string) => string
): string {
  const title = knownTitle(action);
  if (!title) return action.summary;
  const { recipients, sites } = reachOf(action.recipients, name);
  return [
    title,
    recipients.length > 0 &&
      t('botProfile.requestTo', { recipients: recipients.join(', ') }),
    sites.length > 0 &&
      t('botProfile.requestSites', { sites: sites.join(', ') }),
    action.details?.subject,
  ]
    .filter(Boolean)
    .join(' · ');
}

function fieldName(name: string): string {
  const key = name.replace(/_([a-z0-9])/g, (_, next: string) =>
    next.toUpperCase()
  );
  return Object.hasOwn(fieldNames, key)
    ? t(`actionFields.${key as keyof typeof fieldNames}`)
    : name;
}

/**
 * What the owner reads over a value of an action's content. `path` is the
 * field's name, after those of the fields it is in. A connected app's
 * arguments are its own, so they keep the names the app gave them.
 */
export function fieldLabel(
  path: readonly string[],
  action: { details?: ActionDetails; content: Record<string, unknown> }
): string {
  if (action.details?.tool) return path.join('.');
  // The body of a request is all of what it says, not a text.
  const inBody =
    path.length > 1 && path[0] === 'body' && isRoxRequest(action.content);
  return path
    .slice(inBody ? 1 : 0)
    .map(fieldName)
    .join(' · ');
}
