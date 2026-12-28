import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import { entryAction, entrySize, type FeedEntry } from './collapse-runs';
import type { ActivityAction } from './event';

type RecordMergedAction = Extract<ActivityAction, { kind: 'record-merged' }>;

/** "Old Co", "Old Co and Other", "Old Co, Other and 2 more". */
function mergedNames(action: RecordMergedAction): string {
  const names = action.merged.map(
    (record) => record.name ?? t('activity.mergedUnnamed')
  );
  if (names.length === 0) return t('activity.mergedUnnamed');
  if (names.length === 1) return names[0];
  if (names.length <= 3)
    return t('activity.mergedLast', {
      names: names.slice(0, -1).join(', '),
      last: names[names.length - 1],
    });
  return t('activity.mergedMore', {
    names: names.slice(0, 2).join(', '),
    count: names.length - 2,
  });
}

/** Logged time in the interface language: `1h 30m`, `45m`, `2h`. */
function loggedLength(total: number): string {
  const whole = Math.max(0, Math.round(total));
  const hours = Math.floor(whole / 60);
  const minutes = whole % 60;
  if (hours === 0) return t('activity.lengthMinutes', { minutes });
  if (minutes === 0) return t('activity.lengthHours', { hours });
  return t('activity.lengthHoursMinutes', { hours, minutes });
}

/**
 * Which words name the action: the viewer's own ("You created") agree with
 * "you" in languages where verbs do, everyone else's stay neutral.
 */
function voice(viewer: boolean) {
  return viewer ? ('activityYou' as const) : ('activity' as const);
}

/** An action of a newer deployment, by its humanized raw tag. */
function tagWords(tag: string): string {
  return tag.replaceAll('_', ' ');
}

/**
 * How a feed entry reads: the action its line carries (a property run
 * collapses to its net change) and, for runs, the count suffix that follows
 * the entity ("5 times", "3 changes") and its short form for a line too
 * narrow for the words ("×5"). Singles carry no suffix.
 */
export function describeRun(entry: FeedEntry): {
  action: ActivityAction;
  countLabel: string | undefined;
  countShort: string | undefined;
} {
  const action = entryAction(entry);
  const size = entrySize(entry);
  if (size < 2) {
    return { action, countLabel: undefined, countShort: undefined };
  }
  return {
    action,
    countShort: `×${size}`,
    countLabel: match(action.kind)
      .with('property-changed', () => t('activity.runChanges', { count: size }))
      .with('time-logged', () => t('activity.runEntries', { count: size }))
      .otherwise(() => t('activity.runTimes', { count: size })),
  };
}

/**
 * Short verb phrase for one activity action, phrased to follow an actor
 * name: "Sarah <created this>". With a `count` of two or more the count is
 * folded into the phrase ("made 5 edits", "opened this 5 times") so a run
 * without a named entity never reads as "made an edit 5 times". Unknown
 * actions (rows written by a newer deployment) fall back to their humanized
 * raw tag rather than hiding the row. `viewer` says the actor is the reader.
 */
export function describeAction(
  action: ActivityAction,
  count = 1,
  viewer = false
): string {
  const said = voice(viewer);
  if (count < 2) {
    return match(action)
      .with({ kind: 'task-added' }, () => t(`${said}.taskAdded`))
      .with({ kind: 'task-removed' }, () => t(`${said}.taskRemoved`))
      .with({ kind: 'created' }, () => t(`${said}.created`))
      .with({ kind: 'edited' }, () => t(`${said}.edited`))
      .with({ kind: 'opened' }, () => t(`${said}.opened`))
      .with({ kind: 'deleted' }, () => t(`${said}.deleted`))
      .with({ kind: 'messaged' }, () => t(`${said}.messaged`))
      .with({ kind: 'email-sent' }, () => t(`${said}.emailSent`))
      .with({ kind: 'property-changed' }, () => t(`${said}.propertyChanged`))
      .with({ kind: 'participant-added' }, () => t(`${said}.participantAdded`))
      .with({ kind: 'participant-removed' }, () =>
        t(`${said}.participantRemoved`)
      )
      .with({ kind: 'call-started' }, () => t(`${said}.callStarted`))
      .with({ kind: 'responded' }, () => t(`${said}.responded`))
      .with({ kind: 'time-logged' }, (logged) =>
        t(`${said}.timeLogged`, { length: loggedLength(logged.minutes) })
      )
      .with({ kind: 'record-merged' }, (merge) =>
        t(`${said}.recordMerged`, { names: mergedNames(merge) })
      )
      .with({ kind: 'unknown' }, (unknown) =>
        t(`${said}.unknownAction`, { tag: tagWords(unknown.tag) })
      )
      .exhaustive();
  }
  return match(action)
    .with({ kind: 'task-added' }, () => t(`${said}.taskAddedMany`, { count }))
    .with({ kind: 'task-removed' }, () =>
      t(`${said}.taskRemovedMany`, { count })
    )
    .with({ kind: 'created' }, () => t(`${said}.createdMany`, { count }))
    .with({ kind: 'edited' }, () => t(`${said}.editedMany`, { count }))
    .with({ kind: 'opened' }, () => t(`${said}.openedMany`, { count }))
    .with({ kind: 'deleted' }, () => t(`${said}.deletedMany`, { count }))
    .with({ kind: 'messaged' }, () => t(`${said}.messagedMany`, { count }))
    .with({ kind: 'email-sent' }, () => t(`${said}.emailSentMany`, { count }))
    .with({ kind: 'property-changed' }, () =>
      t(`${said}.propertyChangedMany`, { count })
    )
    .with({ kind: 'participant-added' }, () =>
      t(`${said}.participantAddedMany`, { count })
    )
    .with({ kind: 'participant-removed' }, () =>
      t(`${said}.participantRemovedMany`, { count })
    )
    .with({ kind: 'call-started' }, () =>
      t(`${said}.callStartedMany`, { count })
    )
    .with({ kind: 'responded' }, () => t(`${said}.respondedMany`, { count }))
    .with({ kind: 'time-logged' }, (logged) =>
      t(`${said}.timeLoggedMany`, {
        length: loggedLength(logged.minutes),
        count,
      })
    )
    .with({ kind: 'record-merged' }, () =>
      t(`${said}.recordMergedMany`, { count })
    )
    .with({ kind: 'unknown' }, (unknown) =>
      t(`${said}.unknownActionMany`, { tag: tagWords(unknown.tag), count })
    )
    .exhaustive();
}

/**
 * The verb for a row that names its entity: "<actor> <verb> [connector]
 * <entity>". Direct-object actions carry no connector ("created *Doc*");
 * located actions carry the natural preposition ("sent a message *in*
 * #general", "changed Status *on* *Doc*"), which languages with cases
 * replace with a mark that needs none.
 */
export function describeActionForEntity(
  action: ActivityAction,
  viewer = false
): {
  verb: string;
  connector?: string;
} {
  const said = voice(viewer);
  return match(action)
    .with({ kind: 'task-added' }, () => ({
      verb: t(`${said}.taskAddedVerb`),
      connector: t('activity.taskAddedConnector'),
    }))
    .with({ kind: 'task-removed' }, () => ({
      verb: t(`${said}.taskRemovedVerb`),
      connector: t('activity.taskRemovedConnector'),
    }))
    .with({ kind: 'created' }, () => ({ verb: t(`${said}.createdVerb`) }))
    .with({ kind: 'edited' }, () => ({ verb: t(`${said}.editedVerb`) }))
    .with({ kind: 'opened' }, () => ({ verb: t(`${said}.openedVerb`) }))
    .with({ kind: 'deleted' }, () => ({ verb: t(`${said}.deletedVerb`) }))
    .with({ kind: 'messaged' }, () => ({
      verb: t(`${said}.messagedVerb`),
      connector: t('activity.messagedConnector'),
    }))
    .with({ kind: 'email-sent' }, () => ({
      verb: t(`${said}.emailSentVerb`),
      connector: t('activity.emailSentConnector'),
    }))
    .with({ kind: 'property-changed' }, () => ({
      verb: t(`${said}.propertyChangedVerb`),
      connector: t('activity.propertyChangedConnector'),
    }))
    .with({ kind: 'participant-added' }, () => ({
      verb: t(`${said}.participantAddedVerb`),
      connector: t('activity.participantAddedConnector'),
    }))
    .with({ kind: 'participant-removed' }, () => ({
      verb: t(`${said}.participantRemovedVerb`),
      connector: t('activity.participantRemovedConnector'),
    }))
    .with({ kind: 'call-started' }, () => ({
      verb: t(`${said}.callStartedVerb`),
      connector: t('activity.callStartedConnector'),
    }))
    .with({ kind: 'responded' }, () => ({
      verb: t(`${said}.respondedVerb`),
      connector: t('activity.respondedConnector'),
    }))
    .with({ kind: 'time-logged' }, (logged) => ({
      verb: t(`${said}.timeLogged`, { length: loggedLength(logged.minutes) }),
      connector: t('activity.timeLoggedConnector'),
    }))
    .with({ kind: 'record-merged' }, (merge) => ({
      verb: t(`${said}.recordMergedVerb`, { names: mergedNames(merge) }),
      connector: t('activity.recordMergedConnector'),
    }))
    .with({ kind: 'unknown' }, (unknown) => ({
      verb: t(`${said}.unknownAction`, { tag: tagWords(unknown.tag) }),
      connector: t('activity.unknownActionConnector'),
    }))
    .exhaustive();
}
