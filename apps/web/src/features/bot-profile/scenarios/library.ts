import {
  SCENARIO_KINDS,
  SCENARIOS,
  type Scenario,
  type ScenarioNeed,
  type ScenarioTopic,
} from './catalog';

/** What is connected; a service left out is not known yet. */
export type KnownServices = Partial<Record<ScenarioNeed, boolean>>;

/** An inbox, as far as this reads it. Structural, so the wire type satisfies
 *  it without importing the client. */
export type InboxLike = {
  provider: string;
  is_own: boolean;
  needs_calendar_permission: boolean;
  has_calendar_data: boolean;
};

/**
 * What the person connected. The mailbox Rox opens for everyone holds none of
 * their mail yet, so it is not a connected inbox. Calendars come with their own
 * Google and Outlook inboxes that allow it.
 */
export function knownServices(
  inboxes: readonly InboxLike[] | undefined,
  apps: ReadonlySet<string> | undefined
): KnownServices {
  return {
    mail: inboxes?.some((inbox) => inbox.provider !== 'ROX'),
    calendar: inboxes?.some(
      (inbox) =>
        inbox.is_own &&
        (inbox.provider === 'GMAIL' || inbox.provider === 'OUTLOOK') &&
        (!inbox.needs_calendar_permission || inbox.has_calendar_data)
    ),
    google_drive: apps?.has('google_drive'),
    linear: apps?.has('linear'),
  };
}

export type LibraryInput = {
  services: KnownServices;
  /** As the person wrote it in their profile, while it is known. */
  jobTitle?: string;
  /** Templates the catalog offers; undefined until it is read. */
  offeredBots?: readonly string[];
  /** Templates the person already has a bot from. */
  addedBots: readonly string[];
  /** Personal bots the person has. */
  botCount: number;
};

/** How many personal bots one person can have; the server decides. */
const MAX_BOTS = 6;

/** How many scenarios show before the person asks for more. */
const FIRST_COUNT = 6;

// Word beginnings in English and Russian. The first job that fits wins, so a
// "sales manager" is in sales.
const JOB_TOPICS: readonly {
  words: RegExp;
  topics: readonly ScenarioTopic[];
}[] = [
  {
    words: /^(sale|recruit|support|hr$|продаж|клиент|рекрут|поддержк|кадр)/,
    topics: ['mail', 'calendar'],
  },
  {
    words:
      /^(engineer|develop|programm|design|инженер|разработ|программ|дизайн)/,
    topics: ['tasks', 'channels'],
  },
  {
    words:
      /^(lawyer|legal|accountant|analyst|writer|editor|юрист|бухгалт|аналитик|редактор)/,
    topics: ['documents', 'mail'],
  },
  {
    words:
      /^(ceo$|cto$|founder|director|head$|lead|manager|директор|основател|руковод|менеджер|начальник)/,
    topics: ['calendar', 'channels'],
  },
];

function topicsForJob(jobTitle: string | undefined): readonly ScenarioTopic[] {
  const words = (jobTitle ?? '').toLowerCase().split(/[^\p{L}]+/u);
  const job = JOB_TOPICS.find((one) =>
    words.some((word) => one.words.test(word))
  );
  return job?.topics ?? [];
}

/** What the scenario waits for, when that is known not to be connected. */
export function missingNeed(
  scenario: Scenario,
  services: KnownServices
): ScenarioNeed | undefined {
  const { needs } = scenario;
  return needs && services[needs] === false ? needs : undefined;
}

/**
 * The scenarios on offer, best first: those that can start now, then those for
 * the person's job, then those that use what they connected. Ties, and
 * whatever is not known yet, keep the catalog's order.
 */
export function scenarioLibrary(input: LibraryInput): Scenario[] {
  const topics = topicsForJob(input.jobTitle);
  const rank = (scenario: Scenario) => {
    const blocked = missingNeed(scenario, input.services) !== undefined;
    const forJob = topics.includes(scenario.topic);
    const usesConnected =
      scenario.needs !== undefined && input.services[scenario.needs] === true;
    return (blocked ? 4 : 0) + (forJob ? 0 : 2) + (usesConnected ? 0 : 1);
  };

  return SCENARIOS.filter(
    (scenario) =>
      scenario.kind !== 'bot' ||
      (input.botCount < MAX_BOTS &&
        input.offeredBots?.includes(scenario.id) === true &&
        !input.addedBots.includes(scenario.id))
  ).toSorted((a, b) => rank(a) - rank(b));
}

/** The first few of a library, taken from each kind in turn. */
export function firstScenarios(library: readonly Scenario[]): Scenario[] {
  const byKind = SCENARIO_KINDS.map((kind) =>
    library.filter((scenario) => scenario.kind === kind)
  );
  const longest = Math.max(...byKind.map((scenarios) => scenarios.length));
  const mixed = Array.from({ length: longest }, (_, row) =>
    byKind.flatMap((scenarios) => scenarios.slice(row, row + 1))
  ).flat();
  return mixed.slice(0, FIRST_COUNT);
}
