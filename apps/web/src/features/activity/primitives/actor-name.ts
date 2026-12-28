import { t } from '@app/lib/i18n';
import { type Accessor, createMemo } from 'solid-js';
import { match } from 'ts-pattern';
import type { ActivityContext } from '../context/activity-context';
import { parseActor } from '../core/actor';

/** Whether an event is the viewer's own, so its row speaks to them. */
export function isViewer(
  context: Pick<ActivityContext, 'currentUserId'>,
  actorId: string
): boolean {
  return actorId !== '' && actorId === context.currentUserId();
}

/**
 * The name an activity row shows for its actor. The viewer reads "You",
 * other users read their display name, bots read their bot name (the
 * system principal reads "System"), and ids the app cannot parse read
 * "Unknown". Resolvers are created lazily per actor kind so a user row
 * never subscribes to the bots list.
 */
export function createActorName(
  context: Pick<ActivityContext, 'currentUserId' | 'displayName' | 'botName'>,
  actorId: Accessor<string>
): Accessor<string> {
  const resolver = createMemo<Accessor<string>>(() => {
    const id = actorId();
    if (id === context.currentUserId()) return () => t('activity.actorYou');
    return match(parseActor(id))
      .with({ kind: 'user' }, (actor) => {
        const remote = context.displayName(() => actor.id);
        return () => remote() ?? t('activity.actorUnknown');
      })
      .with({ kind: 'bot' }, (actor) => {
        const remote = context.botName(() => actor.botId);
        return () => remote() ?? '';
      })
      .with({ kind: 'unknown' }, () => () => t('activity.actorUnknown'))
      .exhaustive();
  });
  return () => resolver()();
}
