import { t } from '@app/lib/i18n';
import { reachOf, subjectOf } from '../core/activity';
import type { ActionType } from '../core/permissions';

/** An action the way the server keeps it, its line in English. */
export type KeptAction = {
  /** Absent for an action of no known type. */
  actionType?: ActionType | null;
  summary: string;
  recipients: readonly string[];
};

/** Actions narrower than their type. Only their line tells them apart. */
const NARROWER = [
  ['Open a web page', 'botProfile.requestOpenPage'],
  ['Change a skill', 'botProfile.requestChangeSkill'],
  ['Start or steer another agent', 'botProfile.requestOtherAgent'],
] as const;

/** What an action does, in the owner's language. */
export function actionTitle(
  action: Pick<KeptAction, 'actionType' | 'summary'>
): string {
  const narrower = NARROWER.find(([line]) => action.summary.startsWith(line));
  if (narrower) return t(narrower[1]);
  if (!action.actionType) return action.summary;
  const title = t(`botProfile.action_${action.actionType}`);
  if (action.actionType !== 'use_connected_app') return title;
  const tool = /^Use (.+?)(?:: |$)/.exec(action.summary)?.[1];
  return tool ? `${title}: ${tool}` : title;
}

/** An action in one line: what it does, to whom or where, and about what. */
export function actionLine(
  action: KeptAction,
  name: (recipient: string) => string
): string {
  const title = actionTitle(action);
  if (title === action.summary) return title;
  const { recipients, sites } = reachOf(action.recipients, name);
  return [
    title,
    recipients.length > 0 &&
      t('botProfile.requestTo', { recipients: recipients.join(', ') }),
    sites.length > 0 &&
      t('botProfile.requestSites', { sites: sites.join(', ') }),
    subjectOf(action),
  ]
    .filter(Boolean)
    .join(' · ');
}
