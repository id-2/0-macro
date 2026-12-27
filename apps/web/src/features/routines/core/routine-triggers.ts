import { formatLocale, interfaceLanguage, t } from '@app/lib/i18n';
import { formatTimeLabel, getDefaultTimezone } from '@core/util/cron';
import { SYSTEM_PROPERTY_IDS } from '@property/identifiers';
import { match } from 'ts-pattern';
import { z } from 'zod';

export const scheduleTriggerSchema = z.object({
  id: z.string(),
  kind: z.literal('schedule'),
  frequency: z.enum(['hour', 'day', 'week', 'month', 'once', 'custom']),
  time: z.string(),
  daysOfWeek: z.array(z.string()),
  dayOfMonth: z.string(),
  timezone: z.string(),
  onceAt: z.string(),
  cron: z.string(),
});
/** One exact test on an external delivery's JSON payload, as the editor holds it. */
export const payloadTestSchema = z.object({
  /** Keys from the payload's root, joined with dots; `*` steps into every array item. */
  path: z.string(),
  op: z.enum(['equals', 'in', 'notIn', 'glob', 'exists', 'missing']),
  /** A value, or a comma-separated list for `in` and `notIn`. */
  value: z.string(),
});
export type PayloadTestDraft = z.infer<typeof payloadTestSchema>;
export type PayloadTestOp = PayloadTestDraft['op'];

/** Which GitHub App deliveries a `github` trigger watches; empty lists match everything. */
export const githubSelectorSchema = z.object({
  events: z.array(z.string()),
  actions: z.array(z.string()),
  /** `owner/name`. */
  repositories: z.array(z.string()),
  includeBots: z.boolean(),
});
export type GithubSelectorDraft = z.infer<typeof githubSelectorSchema>;

/** The repositories a GitHub trigger can choose from. */
export type GithubRepositoryOptions = {
  /** `owner/name` of every repository Macro's GitHub app reaches for you. */
  names: string[];
  loading: boolean;
  error: boolean;
};

/** One task property a trigger watches; empty values match any change to it. */
export const propertySelectorSchema = z.object({
  definitionId: z.guid(),
  /** Option ids or referenced entity ids, one of which the change must add. */
  values: z.array(z.string()),
});
export type PropertySelectorDraft = z.infer<typeof propertySelectorSchema>;

export const routineTriggerSchema = z.discriminatedUnion('kind', [
  scheduleTriggerSchema,
  z.object({
    id: z.string(),
    kind: z.literal('event'),
    events: z
      .array(
        z.enum([
          'document.created',
          'document.updated',
          'document.deleted',
          'task.created',
          'task.status_changed',
          'task.priority_changed',
          'task.property_changed',
          'task.due',
          'task.starting',
          'email.message_received',
          'email.labeled',
          'channel.created',
          'channel.message_posted',
          'channel.mentioned',
          'channel.message_patched',
          'channel.message_attachment_created',
          'call.started',
          'call.ended',
          'github',
        ])
      )
      .min(1),
    ids: z.array(z.string().uuid()).optional(),
    /** Only for `github`. */
    github: githubSelectorSchema.optional(),
    /** Only for `github`: payload tests that must all pass. */
    match: z.array(payloadTestSchema).optional(),
    /** Only for task property change events. */
    property: propertySelectorSchema.optional(),
    /**
     * Only for new or labeled email: the inboxes (email link ids) it watches, among the
     * owner's own and those shared with them. Absent watches every one.
     */
    inboxes: z.array(z.string().uuid()).optional(),
    /**
     * Only for `email.labeled`: label ids, one of which a thread must gain.
     * Any label when absent.
     */
    labels: z.array(z.string()).optional(),
    /** Yes/no question the event's content must answer with yes. */
    condition: z.string().optional(),
  }),
]);
export type ScheduleTriggerDraft = z.infer<typeof scheduleTriggerSchema>;
export type RoutineTriggerDraft = z.infer<typeof routineTriggerSchema>;
export type EventTriggerDraft = Extract<RoutineTriggerDraft, { kind: 'event' }>;
export type RoutineEventName = EventTriggerDraft['events'][number];
export const routineEventGroups = [
  'Channels',
  'Documents',
  'Tasks',
  'Email',
  'Calls',
  'GitHub',
] as const;
export type RoutineEventGroup = (typeof routineEventGroups)[number];

/** What a kind of trigger is called. */
export function triggerGroupLabel(group: 'Schedule' | RoutineEventGroup) {
  return t(`routinesUi.group_${group}`);
}
type TriggerPreset = Pick<EventTriggerDraft, 'github' | 'match' | 'property'>;

function github(
  events: string[],
  actions: string[] = [],
  match?: PayloadTestDraft[]
): TriggerPreset {
  return {
    github: { events, actions, repositories: [], includeBots: false },
    ...(match ? { match } : {}),
  };
}

function taskProperty(definitionId: string): TriggerPreset {
  return { property: { definitionId, values: [] } };
}

export const routineEvents: {
  value: RoutineEventName;
  label: string;
  group: RoutineEventGroup;
  description: string;
  /** What choosing this item fills in. */
  preset?: TriggerPreset;
}[] = [
  {
    value: 'channel.created',
    get label() {
      return t('routinesUi.channelCreated');
    },
    group: 'Channels',
    get description() {
      return t('routinesUi.aChannelYouCanAccessIsCreated');
    },
  },
  {
    value: 'channel.message_posted',
    get label() {
      return t('routinesUi.messageSentInChannel');
    },
    group: 'Channels',
    get description() {
      return t('routinesUi.someoneSendsAMessageInASelected');
    },
  },
  {
    value: 'channel.mentioned',
    get label() {
      return t('routinesUi.mentionedInChannel');
    },
    group: 'Channels',
    get description() {
      return t('routinesUi.youAreMentionedInASelectedChannel');
    },
  },
  {
    value: 'document.created',
    get label() {
      return t('routinesUi.documentCreated');
    },
    group: 'Documents',
    get description() {
      return t('routinesUi.aDocumentYouCanAccessIsCreated');
    },
  },
  {
    value: 'document.deleted',
    get label() {
      return t('routinesUi.documentDeleted');
    },
    group: 'Documents',
    get description() {
      return t('routinesUi.aSelectedDocumentIsDeleted');
    },
  },
  {
    value: 'task.created',
    get label() {
      return t('routinesUi.taskCreated');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.aTaskYouCanAccessIsCreated');
    },
  },
  {
    value: 'task.status_changed',
    get label() {
      return t('routinesUi.statusChanged');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.aTaskSStatusChangesChooseStatuses');
    },
  },
  {
    value: 'task.priority_changed',
    get label() {
      return t('routinesUi.priorityChanged');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.aTaskSPriorityChangesChoosePriorities');
    },
  },
  {
    value: 'task.property_changed',
    get label() {
      return t('routinesUi.assigneesChanged');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.someoneIsAssignedToATaskOr');
    },
    preset: taskProperty(SYSTEM_PROPERTY_IDS.ASSIGNEES),
  },
  {
    value: 'task.property_changed',
    get label() {
      return t('routinesUi.dueDateChanged');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.aTaskSDueDateIsSet');
    },
    preset: taskProperty(SYSTEM_PROPERTY_IDS.DUE_DATE),
  },
  {
    value: 'task.due',
    get label() {
      return t('routinesUi.taskIsDue');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.atItsDueTimeOr900');
    },
  },
  {
    value: 'task.starting',
    get label() {
      return t('routinesUi.taskStarts');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.atItsStartTimeOr900');
    },
  },
  {
    value: 'task.property_changed',
    get label() {
      return t('routinesUi.projectChanged');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.aTaskMovesToAProjectOr');
    },
    preset: taskProperty(SYSTEM_PROPERTY_IDS.PROJECT),
  },
  {
    value: 'task.property_changed',
    get label() {
      return t('routinesUi.effortChanged');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.aTaskSEffortEstimateChanges');
    },
    preset: taskProperty(SYSTEM_PROPERTY_IDS.EFFORT),
  },
  {
    value: 'task.property_changed',
    get label() {
      return t('routinesUi.anyPropertyChanged');
    },
    group: 'Tasks',
    get description() {
      return t('routinesUi.anyPropertyOnATaskChangesIncluding');
    },
  },
  {
    value: 'email.message_received',
    get label() {
      return t('routinesUi.newEmailReceived');
    },
    group: 'Email',
    get description() {
      return t('routinesUi.newMailArrivesInYourInboxExcludes');
    },
  },
  {
    value: 'email.labeled',
    get label() {
      return t('routinesUi.emailLabeled');
    },
    group: 'Email',
    get description() {
      return t('routinesUi.anEmailGetsAGmailLabelOr');
    },
  },
  {
    value: 'call.started',
    get label() {
      return t('routinesUi.callStarted');
    },
    group: 'Calls',
    get description() {
      return t('routinesUi.aCallYouStartBeginsTheRoutine');
    },
  },
  {
    value: 'call.ended',
    get label() {
      return t('routinesUi.callEnded');
    },
    group: 'Calls',
    get description() {
      return t('routinesUi.aCallYouJoinedEndsTheRoutine');
    },
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.workflowFailed');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.aGithubActionsWorkflowFinishesWithoutPassing');
    },
    preset: github(
      ['workflow_run'],
      ['completed'],
      [
        {
          path: 'workflow_run.conclusion',
          op: 'in',
          value: 'failure, timed_out',
        },
      ]
    ),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.workflowFinished');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.aGithubActionsWorkflowFinishesWhateverIts');
    },
    preset: github(['workflow_run'], ['completed']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.pullRequestOpened');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.someoneOpensAPullRequest');
    },
    preset: github(['pull_request'], ['opened']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.pullRequestMerged');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.aPullRequestIsMerged');
    },
    preset: github(
      ['pull_request'],
      ['closed'],
      [{ path: 'pull_request.merged', op: 'equals', value: 'true' }]
    ),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.reviewRequested');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.someoneAsksForAReviewOnA');
    },
    preset: github(['pull_request'], ['review_requested']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.reviewSubmitted');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.someoneApprovesCommentsOnOrRequestsChanges');
    },
    preset: github(['pull_request_review'], ['submitted']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.issueOpened');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.someoneOpensAnIssue');
    },
    preset: github(['issues'], ['opened']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.commentAdded');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.someoneCommentsOnAnIssueOrPull');
    },
    preset: github(['issue_comment'], ['created']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.codePushed');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.commitsArePushedTestRefEG');
    },
    preset: github(['push']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.releasePublished');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.aReleaseIsPublished');
    },
    preset: github(['release'], ['published']),
  },
  {
    value: 'github',
    get label() {
      return t('routinesUi.anyGithubEvent');
    },
    group: 'GitHub',
    get description() {
      return t('routinesUi.anyEventRoxSGithubAppReceives');
    },
    preset: github([]),
  },
];

// Preserve saved selectors while keeping the creation menu focused on the
// supported product catalog. Editing another field must not drop old triggers.
const legacyEventLabels: Partial<Record<RoutineEventName, string>> = {
  get 'task.property_changed'() {
    return t('routinesUi.propertyChanged');
  },
  get 'document.updated'() {
    return t('routinesUi.documentDetailsChanged');
  },
  get 'channel.message_patched'() {
    return t('routinesUi.messageEdited');
  },
  get 'channel.message_attachment_created'() {
    return t('routinesUi.attachmentAdded');
  },
};

/** How a trigger's panel offers the values of a task property. */
export type TaskTriggerProperty = {
  definitionId: string;
  anyLabel: string;
} & (
  | { kind: 'options' }
  | {
      kind: 'entities';
      entityType: 'USER' | 'INITIATIVE';
      specificLabel: string;
      placeholder: string;
    }
  | { kind: 'none' }
);

const TASK_TRIGGER_PROPERTIES: TaskTriggerProperty[] = [
  {
    definitionId: SYSTEM_PROPERTY_IDS.STATUS,
    get anyLabel() {
      return t('routinesUi.anyStatus');
    },
    kind: 'options',
  },
  {
    definitionId: SYSTEM_PROPERTY_IDS.PRIORITY,
    get anyLabel() {
      return t('routinesUi.anyPriority');
    },
    kind: 'options',
  },
  {
    definitionId: SYSTEM_PROPERTY_IDS.EFFORT,
    get anyLabel() {
      return t('routinesUi.anyEffort');
    },
    kind: 'options',
  },
  {
    definitionId: SYSTEM_PROPERTY_IDS.ASSIGNEES,
    get anyLabel() {
      return t('routinesUi.anyone');
    },
    kind: 'entities',
    entityType: 'USER',
    get specificLabel() {
      return t('routinesUi.specificPeople');
    },
    get placeholder() {
      return t('routinesUi.searchPeople');
    },
  },
  {
    definitionId: SYSTEM_PROPERTY_IDS.PROJECT,
    get anyLabel() {
      return t('routinesUi.anyProject');
    },
    kind: 'entities',
    entityType: 'INITIATIVE',
    get specificLabel() {
      return t('routinesUi.specificProjects');
    },
    get placeholder() {
      return t('routinesUi.searchProjects');
    },
  },
  {
    definitionId: SYSTEM_PROPERTY_IDS.DUE_DATE,
    get anyLabel() {
      return t('routinesUi.anyDate');
    },
    kind: 'none',
  },
];

/** The property a status or priority event reports on its own. */
function eventPropertyId(events: readonly RoutineEventName[]) {
  if (events.length !== 1) return undefined;
  return match(events[0])
    .with('task.status_changed', () => SYSTEM_PROPERTY_IDS.STATUS)
    .with('task.priority_changed', () => SYSTEM_PROPERTY_IDS.PRIORITY)
    .otherwise(() => undefined);
}

export function taskTriggerProperty(
  trigger: EventTriggerDraft
): TaskTriggerProperty | undefined {
  const definitionId =
    trigger.property?.definitionId ?? eventPropertyId(trigger.events);
  return TASK_TRIGGER_PROPERTIES.find(
    (property) => property.definitionId === definitionId
  );
}

/** The trigger narrowed to `values`, kept off the wire when its event already says it all. */
export function withPropertyValues(
  trigger: EventTriggerDraft,
  definitionId: string,
  values: string[]
): EventTriggerDraft {
  const implied = eventPropertyId(trigger.events) === definitionId;
  return {
    ...trigger,
    property: implied && !values.length ? undefined : { definitionId, values },
  };
}

export type EventScopeKind =
  | 'TASK'
  | 'DOCUMENT'
  | 'THREAD'
  | 'CALL_RECORD'
  | 'CHANNEL'
  | 'GITHUB';

export function eventScopeKind(trigger: EventTriggerDraft): EventScopeKind {
  if (trigger.events.includes('github')) return 'GITHUB';
  if (trigger.events.every((event) => event.startsWith('task.'))) return 'TASK';
  if (trigger.events.every((event) => event.startsWith('document.')))
    return 'DOCUMENT';
  if (trigger.events.every((event) => event.startsWith('email.')))
    return 'THREAD';
  if (trigger.events.every((event) => event.startsWith('call.')))
    return 'CALL_RECORD';
  return 'CHANNEL';
}

export const MAX_CONDITION_CHARS = 500;

export function conditionPlaceholder(trigger: EventTriggerDraft) {
  return match(eventScopeKind(trigger))
    .with('THREAD', () => t('routinesUi.isThisEmailAnInvoiceOrA'))
    .with('TASK', () => t('routinesUi.isThisTaskABugReport'))
    .with('DOCUMENT', () => t('routinesUi.isThisDocumentMeetingNotes'))
    .with('CHANNEL', () => t('routinesUi.isSomeoneAskingForHelp'))
    .with('CALL_RECORD', () => t('routinesUi.wasThisACallWithACustomer'))
    .with('GITHUB', () => t('routinesUi.doesThisFailureLookLikeAFlaky'))
    .exhaustive();
}

export function isGlobalEvent(events: readonly RoutineEventName[]) {
  return events.every(
    (event) =>
      event.endsWith('.created') ||
      event === 'email.message_received' ||
      event === 'email.labeled' ||
      event === 'call.started' ||
      event === 'call.ended' ||
      event === 'github'
  );
}

/** Chip label for a call trigger's global scope. */
export function callEventScopeLabel(events: readonly RoutineEventName[]) {
  const started = events.includes('call.started');
  const ended = events.includes('call.ended');
  if (started && ended) return t('routinesUi.yourCalls');
  if (started) return t('routinesUi.callsYouStart');
  return t('routinesUi.callsYouJoin');
}

function sameNames(left: readonly string[], right: readonly string[]) {
  const sorted = right.toSorted();
  return (
    left.length === right.length &&
    left.toSorted().every((name, index) => name === sorted[index])
  );
}

/** A preset's label while the selector is still that preset's, else its events. */
function githubTriggerLabel(selector: GithubSelectorDraft | undefined) {
  const preset = routineEvents.find(
    (item) =>
      item.preset?.github !== undefined &&
      selector !== undefined &&
      sameNames(item.preset.github.events, selector.events) &&
      sameNames(item.preset.github.actions, selector.actions)
  );
  if (preset) return preset.label;
  if (!selector?.events.length) return t('routinesUi.anyGithubEvent');
  return t('routinesUi.githubEvents2', { events: selector.events.join(', ') });
}

/** The menu item for one of a Macro trigger's events. */
function routineEventItem(trigger: EventTriggerDraft, name: RoutineEventName) {
  const property =
    name === 'task.property_changed'
      ? trigger.property?.definitionId
      : undefined;
  return routineEvents.find(
    (item) =>
      item.value === name && item.preset?.property?.definitionId === property
  );
}

/** What the trigger's events are, for its settings panel. */
export function eventTriggerDescription(trigger: EventTriggerDraft) {
  if (trigger.events.includes('github')) {
    const label = githubTriggerLabel(trigger.github);
    const github = routineEvents.filter((item) => item.value === 'github');
    return (
      github.find((item) => item.label === label) ??
      github.find((item) => item.preset?.github?.events.length === 0)
    )?.description;
  }
  return trigger.events
    .map((name) => routineEventItem(trigger, name)?.description)
    .join(' ');
}

/** One event's name in words, such as "New email received". */
export function eventLabel(event: string): string {
  return (
    routineEvents.find((item) => item.value === event)?.label ??
    legacyEventLabels[event as RoutineEventName] ??
    event
  );
}

export function eventTriggerLabel(trigger: EventTriggerDraft) {
  if (trigger.events.includes('github'))
    return githubTriggerLabel(trigger.github);
  return trigger.events
    .map(
      (event) =>
        routineEventItem(trigger, event)?.label ??
        legacyEventLabels[event] ??
        event
    )
    .join(', ');
}
export type TriggerFrequency = ScheduleTriggerDraft['frequency'];
export const triggerFrequencies: { value: TriggerFrequency; label: string }[] =
  [
    {
      value: 'hour',
      get label() {
        return t('routinesUi.hourly');
      },
    },
    {
      value: 'day',
      get label() {
        return t('routinesUi.daily');
      },
    },
    {
      value: 'week',
      get label() {
        return t('routinesUi.weekly');
      },
    },
    {
      value: 'month',
      get label() {
        return t('routinesUi.monthly');
      },
    },
    {
      value: 'once',
      get label() {
        return t('routinesUi.once');
      },
    },
    {
      value: 'custom',
      get label() {
        return t('routinesUi.customCron');
      },
    },
  ];
export function newScheduleTrigger(
  frequency: TriggerFrequency,
  timezone = getDefaultTimezone()
): ScheduleTriggerDraft {
  return {
    id: crypto.randomUUID(),
    kind: 'schedule',
    frequency,
    time: '09:00',
    daysOfWeek: ['2'],
    dayOfMonth: '1',
    timezone,
    onceAt: '',
    cron: '0 0 9 * * *',
  };
}
/** As many inboxes as one email trigger may pick. */
export const MAX_INBOXES = 25;

function validateEventTrigger(
  trigger: EventTriggerDraft,
  creating: boolean
): string | null {
  if (!trigger.events.length) return t('routinesUi.chooseAnActivityEvent');
  if (creating && trigger.ids?.length === 0)
    return t('routinesUi.chooseAtLeastOneItemForThis');
  if ((trigger.ids?.length ?? 0) > 100)
    return t('routinesUi.chooseUpTo100ItemsPerEvent');
  if ((trigger.property?.values.length ?? 0) > 100)
    return t('routinesUi.chooseUpTo100ValuesPerEvent');
  if ((trigger.inboxes?.length ?? 0) > MAX_INBOXES)
    return t('routinesUi.chooseUpToMaxInboxesPerEmail', { max: MAX_INBOXES });
  if ((trigger.labels?.length ?? 0) > 100)
    return t('routinesUi.chooseUpTo100LabelsPerEvent');
  if ([...(trigger.condition?.trim() ?? '')].length > MAX_CONDITION_CHARS)
    return t('routinesUi.keepTheConditionUnderMaxCharacters', {
      max: MAX_CONDITION_CHARS,
    });
  return (
    validateGithubSelector(trigger.github) ??
    validatePayloadTests(trigger.match)
  );
}

const GITHUB_NAME = /^[a-z_]{1,64}$/;
const GITHUB_REPOSITORY = /^[^/\s]+\/[^/\s]+$/;
export const MAX_PAYLOAD_TESTS = 16;
const MAX_PAYLOAD_VALUES = 50;
const MAX_PAYLOAD_VALUE_CHARS = 500;

function validateGithubSelector(
  selector: GithubSelectorDraft | undefined
): string | null {
  if (!selector) return null;
  if (selector.events.length > 32 || selector.actions.length > 32)
    return t('routinesUi.chooseUpTo32GithubEventsAnd');
  if (
    ![...selector.events, ...selector.actions].every((name) =>
      GITHUB_NAME.test(name)
    )
  )
    return t('routinesUi.githubEventAndActionNamesAreLowercase');
  if (selector.repositories.length > 100)
    return t('routinesUi.chooseUpTo100Repositories');
  if (!selector.repositories.every((name) => GITHUB_REPOSITORY.test(name)))
    return t('routinesUi.nameRepositoriesAsOwnerName');
  return null;
}

/** A test's values: its list for `in` and `notIn`, split on commas. */
export function payloadTestValues(test: PayloadTestDraft): string[] {
  return test.value
    .split(',')
    .map((value) => value.trim())
    .filter(Boolean);
}

function validatePayloadTests(
  tests: PayloadTestDraft[] | undefined
): string | null {
  if (!tests) return null;
  if (tests.length > MAX_PAYLOAD_TESTS)
    return t('routinesUi.addUpToMaxPayloadTests', { max: MAX_PAYLOAD_TESTS });
  for (const test of tests) {
    const segments = test.path.split('.');
    if (segments.length > 16 || segments.some((segment) => !segment.trim()))
      return t('routinesUi.writeEachPayloadFieldAsKeysJoined');
    if (test.op === 'exists' || test.op === 'missing') continue;
    if (!test.value.trim())
      return t('routinesUi.givePathAValueToTest', { path: test.path });
    if ([...test.value].length > MAX_PAYLOAD_VALUE_CHARS)
      return t('routinesUi.keepPayloadTestValuesUnderMaxCharacters', {
        max: MAX_PAYLOAD_VALUE_CHARS,
      });
    if (
      (test.op === 'in' || test.op === 'notIn') &&
      payloadTestValues(test).length > MAX_PAYLOAD_VALUES
    )
      return t('routinesUi.listUpToMaxValuesPerPayload', {
        max: MAX_PAYLOAD_VALUES,
      });
  }
  return null;
}
export function validateTriggers(
  triggers: RoutineTriggerDraft[],
  creating = false
): string | null {
  if (!triggers.length) return t('routinesUi.addATriggerToTellThisRoutine');
  const events = triggers.filter((trigger) => trigger.kind === 'event');
  const scheduleCount = triggers.length - events.length;
  if (scheduleCount + Number(events.length > 0) > 16)
    return t('routinesUi.aRoutineCanHaveUpTo16');
  if (events.length > 32) return t('routinesUi.aRoutineCanHaveUpTo32');
  for (const trigger of triggers) {
    if (trigger.kind === 'event') {
      const error = validateEventTrigger(trigger, creating);
      if (error) return error;
      continue;
    }
    if (trigger.frequency === 'once') {
      const at = new Date(trigger.onceAt).getTime();
      if (!Number.isFinite(at)) return t('routinesUi.chooseADateAndTimeForThe');
      if (creating && at <= Date.now())
        return t('routinesUi.chooseAFutureTimeForTheOne');
      continue;
    }
    if (trigger.frequency === 'custom') {
      const parts = trigger.cron.trim().split(/\s+/);
      if (
        parts.length < 6 ||
        parts.length > 7 ||
        parts.some((part) => !/^[-\w*/?,]+$/.test(part))
      )
        return t('routinesUi.useACronExpressionWithSecondsMinutes');
    } else if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(trigger.time))
      return t('routinesUi.chooseAValidTime');
    if (trigger.frequency === 'week' && !trigger.daysOfWeek.length)
      return t('routinesUi.selectAtLeastOneDayForThe');
    if (
      trigger.frequency === 'month' &&
      (!/^\d+$/.test(trigger.dayOfMonth) ||
        Number(trigger.dayOfMonth) < 1 ||
        Number(trigger.dayOfMonth) > 31)
    )
      return t('routinesUi.chooseADayBetween1And31');
    try {
      new Intl.DateTimeFormat(undefined, { timeZone: trigger.timezone });
    } catch {
      return t('routinesUi.chooseAValidTimeZone');
    }
  }
  return null;
}
/** Cron day numbers (1 is Sunday) in the order a week reads, Monday first. */
const WEEK_ORDER = ['2', '3', '4', '5', '6', '7', '1'];
type CronDay = 1 | 2 | 3 | 4 | 5 | 6 | 7;
const CRON_DAY_NAMES = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT'];

/** Weekly days in words: "Weekdays", "Mondays", "Mon, Wed and Fri". */
function describeDays(days: readonly string[]): string {
  const sorted = WEEK_ORDER.filter((day) => days.includes(day));
  // No days chosen yet: the schedule is still being set up.
  if (!sorted.length) return t('routinesUi.weekly');
  const key = sorted.join(',');
  if (sorted.length === 7) return t('routinesUi.everyDay');
  if (key === '2,3,4,5,6') return t('routinesUi.weekdays');
  if (key === '7,1') return t('routinesUi.weekends');
  const [only] = sorted;
  if (sorted.length === 1 && only)
    return t(`routinesUi.days_${Number(only) as CronDay}`);
  const names = sorted.map((day) =>
    t(`routinesUi.day_${Number(day) as CronDay}`)
  );
  return t('routinesUi.firstAndLast', {
    first: names.slice(0, -1).join(', '),
    last: names.at(-1) ?? '',
  });
}

function ordinal(day: number): string {
  if (interfaceLanguage() !== 'en') return String(day);
  const tens = day % 100;
  if (tens >= 11 && tens <= 13) return `${day}th`;
  return `${day}${match(day % 10)
    .with(1, () => 'st')
    .with(2, () => 'nd')
    .with(3, () => 'rd')
    .otherwise(() => 'th')}`;
}

/** A cron day-of-week field as day numbers, or undefined if it isn't one. */
function cronDays(field: string): string[] | undefined {
  if (field === '*' || field === '?') return [...WEEK_ORDER];
  const value = (part: string) => {
    const index = CRON_DAY_NAMES.indexOf(part.toUpperCase());
    const day = index >= 0 ? index + 1 : Number(part);
    return Number.isInteger(day) && day >= 1 && day <= 7 ? day : undefined;
  };
  const days = new Set<string>();
  for (const part of field.split(',')) {
    const [from, to = from] = part.split('-');
    const start = value(from ?? '');
    const end = value(to ?? '');
    if (start === undefined || end === undefined || start > end) return;
    for (let day = start; day <= end; day++) days.add(String(day));
  }
  return [...days];
}

const pad = (value: string) => value.padStart(2, '0');

/**
 * A cron expression in words when it is a plain daily, weekly or monthly
 * schedule, such as one written with a day range ("2-6") through the API.
 */
export function describeCronExpression(cron: string): string | undefined {
  const [second, minute, hour, day, month, weekday, year] = cron
    .trim()
    .split(/\s+/);
  if (second !== '0' || month !== '*' || (year && year !== '*')) return;
  if (!minute || !/^\d+$/.test(minute) || weekday === undefined) return;
  if (hour === '*' && day === '*' && (weekday === '*' || weekday === '?'))
    return minute === '0'
      ? t('routinesUi.everyHour')
      : t('routinesUi.everyHourAtMinute', { minute: pad(minute) });
  if (!hour || !/^\d+$/.test(hour)) return;
  const time = formatTimeLabel(`${pad(hour)}:${pad(minute)}`);
  if (day && /^\d+$/.test(day) && (weekday === '*' || weekday === '?'))
    return t('routinesUi.monthlyOnTheDayAtTime', {
      day: ordinal(Number(day)),
      time,
    });
  if (day !== '*' && day !== '?') return;
  const days = cronDays(weekday);
  return days?.length
    ? t('routinesUi.whenAtTime', { when: describeDays(days), time })
    : undefined;
}

/** A one-off time in the viewer's words, such as "Oct 31 at 9:00 AM". */
function describeOnce(onceAt: string): string {
  const at = new Date(onceAt);
  if (!onceAt || Number.isNaN(at.getTime())) return t('routinesUi.once');
  const sameYear = at.getFullYear() === new Date().getFullYear();
  const date = at.toLocaleDateString(formatLocale(), {
    month: 'short',
    day: 'numeric',
    ...(sameYear ? {} : { year: 'numeric' }),
  });
  const time = at.toLocaleTimeString(formatLocale(), {
    hour: 'numeric',
    minute: '2-digit',
  });
  return t('routinesUi.whenAtTime', { when: date, time });
}

/**
 * One trigger as it reads in a list, such as "Weekdays at 9:00 AM" or "New
 * email received", without its time zone.
 */
export function describeTrigger(trigger: RoutineTriggerDraft): string {
  if (trigger.kind === 'event') return eventTriggerLabel(trigger);
  const time = formatTimeLabel(trigger.time);
  return match(trigger.frequency)
    .with('week', () =>
      t('routinesUi.whenAtTime', {
        when: describeDays(trigger.daysOfWeek),
        time,
      })
    )
    .with('month', () => {
      const day = Number(trigger.dayOfMonth);
      return Number.isInteger(day) && day >= 1 && day <= 31
        ? t('routinesUi.monthlyOnTheDayAtTime', { day: ordinal(day), time })
        : t('routinesUi.monthlyAtTime', { time });
    })
    .with('day', () => t('routinesUi.everyDayAtTime', { time }))
    .with('hour', () => t('routinesUi.everyHour'))
    .with('once', () => describeOnce(trigger.onceAt))
    .with(
      'custom',
      () =>
        describeCronExpression(trigger.cron) ??
        t('routinesUi.customScheduleCron', { cron: trigger.cron.trim() })
    )
    .exhaustive();
}

/** What kind of thing starts a trigger, for the icon beside it. */
export type TriggerKind =
  | 'schedule'
  | 'email'
  | 'task'
  | 'document'
  | 'channel'
  | 'call'
  | 'github';

export function triggerKind(trigger: RoutineTriggerDraft): TriggerKind {
  if (trigger.kind === 'schedule') return 'schedule';
  return match(eventScopeKind(trigger))
    .returnType<TriggerKind>()
    .with('THREAD', () => 'email')
    .with('TASK', () => 'task')
    .with('DOCUMENT', () => 'document')
    .with('CALL_RECORD', () => 'call')
    .with('CHANNEL', () => 'channel')
    .with('GITHUB', () => 'github')
    .exhaustive();
}

/** A compact trigger line; the caller keeps all labels for details and search. */
export function summarizeTriggerLabels(labels: string[]): string {
  const [first] = labels;
  if (!first) return '';
  return labels.length > 1 ? `${first} +${labels.length - 1}` : first;
}

export function describeTriggers(triggers: RoutineTriggerDraft[]): string {
  return summarizeTriggerLabels(
    triggers.map((trigger) =>
      trigger.kind === 'event'
        ? eventTriggerLabel(trigger)
        : (triggerFrequencies.find((f) => f.value === trigger.frequency)
            ?.label ?? t('routinesUi.scheduled'))
    )
  );
}

export function hasOnlyScheduledTriggers(
  triggers: RoutineTriggerDraft[] | undefined
): boolean {
  return (
    triggers !== undefined &&
    triggers.length > 0 &&
    triggers.every((trigger) => trigger.kind === 'schedule')
  );
}
