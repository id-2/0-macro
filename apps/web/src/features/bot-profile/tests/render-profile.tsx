import { render } from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { BotProfileRoot } from '../bot-profile-root';
import type { SiteAccess } from '../browser/browser';
import {
  type BotProfileCapabilities,
  BotProfileProvider,
  type Outcome,
  type Read,
} from '../context/bot-profile-context';
import type {
  ActionRequest,
  ExternalAction,
  WorkSession,
  WorkStep,
} from '../core/activity';
import type { BotMemory } from '../core/memory';
import type { Grant, ModeSetting } from '../core/permissions';
import type { ProfileBot } from '../core/profile-bot';
import type { BotProfileTab } from '../core/route';
import type { BotSkill } from '../core/skills';
import type { AutomationRuns, BotAutomations } from '../schedule/automations';
import type { SpendLimit, SpendReport } from '../spend/spend';
import { createFakeBrowser } from './fake-browser';

export const BOT: ProfileBot = {
  id: 'bot-1',
  name: 'Mail helper',
  handle: 'mail',
  instructions: 'Sort my mail.',
  isDefault: false,
  apps: { scope: 'owner_connections' },
  reach: { scope: 'all', channelIds: [] },
};

type Stored = {
  /** Undefined once it is deleted, or when it was never the viewer's. */
  bot?: ProfileBot;
  requests: ActionRequest[];
  actions: ExternalAction[];
  sessions: WorkSession[];
  steps: Record<string, WorkStep[]>;
  memory: BotMemory;
  skills: BotSkill[];
  modes: ModeSetting[];
  grants: Grant[];
  initiative: boolean;
  /** The provider of a saved API key. */
  apiKey?: string;
  automations: number;
  timeZone: string;
  schedule: BotAutomations;
  runs: AutomationRuns;
  limit: SpendLimit;
  /** By how many days they cover. */
  reports: Record<number, SpendReport>;
  sites: SiteAccess[];
};

const NO_SPEND: SpendReport = { days: [], automations: [] };

/** A limit of 50 dollars with nothing spent of it. */
export const LIMIT: SpendLimit = {
  limitMicros: 50_000_000,
  spentMicros: 0,
  remainingMicros: 50_000_000,
  level: 'open',
  resetsAt: '2026-12-22T00:00:00Z',
  defaultRunCapMicros: 5_000_000,
  bot: { spentMicros: 0, caps: {} },
};

const EMPTY: Stored = {
  bot: BOT,
  requests: [],
  actions: [],
  sessions: [],
  steps: {},
  memory: { shared: { revision: 1, entries: [] }, own: [] },
  skills: [],
  modes: [],
  grants: [],
  initiative: false,
  automations: 0,
  timeZone: 'UTC',
  schedule: { own: [], others: [] },
  runs: { costs: {}, firings: {} },
  limit: LIMIT,
  reports: {},
  sites: [],
};

/** The profile's services in memory: what one mount saves the next one reads. */
export function createFakeService(
  initial: Partial<Stored> = {},
  browser = createFakeBrowser({ available: false, session: null })
) {
  const [stored, setStored] = createSignal<Stored>({ ...EMPTY, ...initial });
  const [down, setDown] = createSignal(false);
  /** What the next change answers instead of being made. */
  let refusal: Outcome | undefined;
  /** What the next deletion answers after deleting the bot. */
  let unfinished: Outcome | undefined;

  const change = async (
    update: (current: Stored) => Partial<Stored>
  ): Promise<Outcome> => {
    const refused = refusal;
    refusal = undefined;
    if (refused) return refused;
    setStored((current) => ({ ...current, ...update(current) }));
    return { ok: true };
  };
  const changeBot = (update: Partial<ProfileBot>) =>
    change(({ bot }) => ({ bot: bot && { ...bot, ...update } }));
  const read = <T,>(select: (current: Stored) => T): Read<T> => ({
    status: () => (down() ? 'failed' : 'ready'),
    data: () => (down() ? undefined : select(stored())),
    retry: () => setDown(false),
  });

  const capabilities: BotProfileCapabilities = {
    bot: () => ({
      bot: {
        status: () => 'ready',
        data: () => ({ bot: stored().bot }),
        retry: () => undefined,
      },
      saveIdentity: (identity) => changeBot(identity),
      saveInstructions: (instructions) => changeBot({ instructions }),
      saveApps: (apps) => changeBot({ apps }),
      saveReach: (reach) => changeBot({ reach }),
      pause: () => changeBot({ pausedAt: '2026-12-21T10:00:00Z' }),
      resume: () => changeBot({ pausedAt: undefined }),
      remove: async () => {
        const removed = await change(() => ({ bot: undefined }));
        const left = unfinished;
        unfinished = undefined;
        return left ?? removed;
      },
      uploadPicture: async () => 'https://static.example/picture.png',
    }),
    activity: () => ({
      requests: read(({ requests }) => requests),
      actions: read(({ actions }) => actions),
      sessions: read(({ sessions }) => sessions),
      hasOlder: () => false,
      loadingOlder: () => false,
      loadOlder: () => undefined,
      proposalCount: () => 0,
      answer: async (requestId, answer) => {
        const answered = await change(({ requests }) => ({
          requests: requests.filter(({ id }) => id !== requestId),
        }));
        if (answered.ok) answers.push([requestId, answer]);
        return answered;
      },
    }),
    steps: (sessionId) => read(({ steps }) => steps[sessionId()] ?? []),
    memory: () => ({
      memory: read(({ memory }) => memory),
      editShared: async (line, revision, content) => {
        if (revision !== stored().memory.shared.revision)
          return { ok: false, status: 409 };
        return change(({ memory }) => ({
          memory: {
            ...memory,
            shared: {
              revision: revision + 1,
              entries: memory.shared.entries.map((entry) =>
                entry.line === line ? { line, content } : entry
              ),
            },
          },
        }));
      },
      removeShared: async (line, revision) => {
        if (revision !== stored().memory.shared.revision)
          return { ok: false, status: 409 };
        return change(({ memory }) => ({
          memory: {
            ...memory,
            shared: {
              revision: revision + 1,
              entries: memory.shared.entries
                .filter((entry) => entry.line !== line)
                .map((entry, index) => ({ ...entry, line: index + 1 })),
            },
          },
        }));
      },
      editOwn: (id, content) =>
        change(({ memory }) => ({
          memory: {
            ...memory,
            own: memory.own.map((entry) =>
              entry.id === id ? { ...entry, content } : entry
            ),
          },
        })),
      removeOwn: (id) =>
        change(({ memory }) => ({
          memory: {
            ...memory,
            own: memory.own.filter((entry) => entry.id !== id),
          },
        })),
    }),
    skills: () => ({
      skills: read(({ skills }) => skills),
      setEnabled: (skillId, enabled) =>
        change(({ skills }) => ({
          skills: skills.map((skill) =>
            skill.id === skillId ? { ...skill, enabled } : skill
          ),
        })),
    }),
    permissions: () => ({
      modes: read(({ modes }) => modes),
      setMode: (actionType, mode) =>
        change(({ modes }) => ({
          modes: modes.map((setting) =>
            setting.actionType === actionType ? { actionType, mode } : setting
          ),
        })),
      grants: read(({ grants }) => grants),
      revoke: (grantId) =>
        change(({ grants }) => ({
          grants: grants.filter((grant) => grant.id !== grantId),
        })),
    }),
    initiative: () => ({
      initiative: read(({ initiative }) => ({ enabled: initiative })),
      setEnabled: (enabled) => change(() => ({ initiative: enabled })),
    }),
    apiKey: () => ({
      key: read(({ apiKey }) => ({ provider: apiKey })),
      remove: () => change(() => ({ apiKey: undefined })),
    }),
    belongings: () =>
      read(({ automations, memory, sites }) => ({
        automations,
        logins: sites.filter(({ login }) => login).length,
        memories: memory.own.length,
      })),
    connectedApps: () => read(() => []),
    timeZone: () => () => stored().timeZone,
    automations: () => ({
      automations: read(({ schedule }) => schedule),
      setPriority: (automationId, priority) =>
        change(({ schedule }) => ({
          schedule: {
            ...schedule,
            own: schedule.own.map((one) =>
              one.id === automationId ? { ...one, priority } : one
            ),
          },
        })),
    }),
    runs: () => read(({ runs }) => runs),
    spend: (_, days) => ({
      limit: read(({ limit }) => limit),
      report: read(({ reports }) => reports[days()] ?? NO_SPEND),
      saveCaps: (caps) =>
        change(({ limit }) => ({
          limit: { ...limit, bot: { ...limit.bot, caps } },
        })),
    }),
    links: () => ({
      openAutomation: () => undefined,
      openTab: () => undefined,
    }),
    browser: () => browser.source,
    sites: () => ({
      sites: read(({ sites }) => sites),
      add: (site) => change(({ sites }) => ({ sites: [...sites, { site }] })),
      remove: (site) =>
        change(({ sites }) => ({
          sites: sites.filter((one) => one.site !== site),
        })),
      signOut: (site) =>
        change(({ sites }) => ({
          sites: sites.map((one) => (one.site === site ? { site } : one)),
        })),
    }),
  };

  const answers: [requestId: string, answer: string][] = [];

  return {
    capabilities,
    stored,
    /** What was approved and denied, in order. */
    answers,
    /** Changes what is stored from outside the open profile. */
    update: (next: Partial<Stored>) =>
      setStored((current) => ({ ...current, ...next })),
    refuseNext: (
      status: number,
      why: Partial<Extract<Outcome, { ok: false }>> = {}
    ) => {
      refusal = { ...why, ok: false, status };
    },
    leaveNextDeletionUnfinished: () => {
      unfinished = { ok: false, status: 503 };
    },
    setDown,
  };
}

/** Mounts the whole profile over a fake service, with the URL as signals. */
export function renderProfile(
  service: ReturnType<typeof createFakeService>,
  initialTab: BotProfileTab = 'activity'
) {
  const [tab, setTab] = createSignal(initialTab);
  const deleted: string[] = [];
  const openedSessions: string[] = [];
  const openedAutomations: string[] = [];

  const result = render(() => (
    <BotProfileProvider
      value={{
        capabilities: {
          ...service.capabilities,
          links: () => ({
            openAutomation: (id) => openedAutomations.push(id),
            openTab: setTab,
          }),
        },
        host: {
          openSession: (id) => openedSessions.push(id),
          openChat: () => undefined,
          openConnections: () => undefined,
          onDeleted: (name) => deleted.push(name),
        },
        slots: {
          Proposals: () => null,
          InstructionsEditor: (props) => (
            <textarea
              aria-label="Instructions text"
              value={props.markdown}
              disabled={props.disabled}
              onInput={(event) => props.onChange(event.currentTarget.value)}
            />
          ),
          AppPicker: (props) => (
            <button
              type="button"
              onClick={() =>
                props.onChange([{ app_slug: 'linear', server_name: 'Linear' }])
              }
            >
              Pick Linear
            </button>
          ),
          ChannelPicker: () => null,
        },
      }}
    >
      <BotProfileRoot location={{ botId: () => BOT.id, tab, setTab }} />
    </BotProfileProvider>
  ));
  return { ...result, tab, deleted, openedSessions, openedAutomations };
}
