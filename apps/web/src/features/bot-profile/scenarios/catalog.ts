/** What a scenario is about; a person's job makes some topics come first. */
export type ScenarioTopic =
  | 'mail'
  | 'calendar'
  | 'tasks'
  | 'channels'
  | 'documents'
  | 'personal';

/** An app from the connector catalog that a scenario works with. */
export type ScenarioApp = 'google_drive' | 'linear';

/** What has to be connected first. Rox syncs mail and calendars itself, so
 *  those are an inbox and its calendar, not apps from the catalog. */
export type ScenarioNeed = 'mail' | 'calendar' | ScenarioApp;

/** Days are numbered as cron does it here: 1 is Sunday, 7 is Saturday. */
export type ScenarioTrigger =
  | { kind: 'week'; time: string; days: readonly string[] }
  | { kind: 'event'; event: 'call.ended' };

type ScenarioBase = { topic: ScenarioTopic; needs?: ScenarioNeed };

const WEEKDAYS = ['2', '3', '4', '5', '6'];

// Each list is in the order shown to someone Rox knows nothing about yet.
// The texts are in the `botScenarios` messages, by id.

const REQUESTS = [
  { id: 'waiting_for_me', topic: 'mail', needs: 'mail' },
  { id: 'fit_today', topic: 'personal' },
  { id: 'missed_talk', topic: 'channels' },
  { id: 'next_meeting', topic: 'calendar', needs: 'calendar' },
  { id: 'stuck_tasks', topic: 'tasks' },
  { id: 'notes_to_document', topic: 'documents' },
  { id: 'month_invoices', topic: 'mail', needs: 'mail' },
  { id: 'last_call', topic: 'calendar' },
  { id: 'team_update', topic: 'channels' },
  { id: 'quiet_hours', topic: 'calendar', needs: 'calendar' },
  { id: 'short_trip', topic: 'personal' },
  { id: 'drive_file', topic: 'documents', needs: 'google_drive' },
] as const satisfies readonly ({ id: string } & ScenarioBase)[];

const AUTOMATIONS = [
  {
    id: 'morning_mail',
    topic: 'mail',
    needs: 'mail',
    trigger: { kind: 'week', time: '08:30', days: WEEKDAYS },
  },
  {
    id: 'day_tasks',
    topic: 'tasks',
    trigger: { kind: 'week', time: '09:00', days: WEEKDAYS },
  },
  {
    id: 'after_call',
    topic: 'calendar',
    trigger: { kind: 'event', event: 'call.ended' },
  },
  {
    id: 'open_mentions',
    topic: 'channels',
    trigger: { kind: 'week', time: '16:00', days: WEEKDAYS },
  },
  {
    id: 'week_in_ten_lines',
    topic: 'personal',
    trigger: { kind: 'week', time: '16:30', days: ['6'] },
  },
  {
    id: 'tomorrow_start',
    topic: 'calendar',
    needs: 'calendar',
    trigger: { kind: 'week', time: '19:00', days: ['1', '2', '3', '4', '5'] },
  },
  {
    id: 'new_documents',
    topic: 'documents',
    trigger: { kind: 'week', time: '10:00', days: ['2'] },
  },
  {
    id: 'linear_week',
    topic: 'tasks',
    needs: 'linear',
    trigger: { kind: 'week', time: '09:30', days: ['2'] },
  },
] as const satisfies readonly ({
  id: string;
  trigger: ScenarioTrigger;
} & ScenarioBase)[];

/** Bots by Rox; their names and pictures come from the extension catalog. */
const BOTS = [
  { templateId: 'rox.bots.letter-sorter', topic: 'mail', needs: 'mail' },
  { templateId: 'rox.bots.day-outline', topic: 'personal' },
  { templateId: 'rox.bots.deadline-guard', topic: 'tasks' },
  {
    templateId: 'rox.bots.meeting-brief',
    topic: 'calendar',
    needs: 'calendar',
  },
  { templateId: 'rox.bots.channel-echo', topic: 'channels' },
  { templateId: 'rox.bots.document-digest', topic: 'documents' },
] as const satisfies readonly ({ templateId: string } & ScenarioBase)[];

/** A text for the message field, which the person sends themselves. */
export type RequestScenario = ScenarioBase & {
  kind: 'request';
  id: (typeof REQUESTS)[number]['id'];
};

/** A routine the bot gets as a draft, held until its owner tries it out. */
export type AutomationScenario = ScenarioBase & {
  kind: 'automation';
  id: (typeof AUTOMATIONS)[number]['id'];
  trigger: ScenarioTrigger;
};

/** A bot from the catalog that the person can add beside this one. */
export type BotScenario = ScenarioBase & {
  kind: 'bot';
  /** Its template's id. */
  id: string;
};

export type Scenario = RequestScenario | AutomationScenario | BotScenario;
export type ScenarioKind = Scenario['kind'];

/** The kinds, in the order their groups are shown. */
export const SCENARIO_KINDS = ['request', 'automation', 'bot'] as const;

export const SCENARIOS: readonly Scenario[] = [
  ...REQUESTS.map((one): Scenario => ({ kind: 'request', ...one })),
  ...AUTOMATIONS.map((one): Scenario => ({ kind: 'automation', ...one })),
  ...BOTS.map(
    ({ templateId, ...one }): Scenario => ({
      kind: 'bot',
      id: templateId,
      ...one,
    })
  ),
];
