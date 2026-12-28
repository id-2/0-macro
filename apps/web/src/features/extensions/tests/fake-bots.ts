import { err, ok } from 'neverthrow';
import { type Accessor, createSignal } from 'solid-js';
import type {
  BotsSource,
  ExtensionsSource,
  Loadable,
} from '../context/extensions-context';
import type { BotPart, BotTemplate, OwnBot, TemplateBot } from '../core/bots';
import type { Change, Plan } from '../core/types';

export const INBOX_ID = 'rox.bots.letter-sorter';
export const DEALS_ID = 'rox.bots.deal-radar';
export const DEADLINE_ID = 'rox.bots.deadline-guard';

export const INBOX: BotTemplate = {
  id: INBOX_ID,
  version: '1.0.0',
  name: { en: 'Letter Sorter', ru: 'Разборщик писем' },
  description: { en: 'Sorts new mail.', ru: 'Раскладывает новую почту.' },
  avatar: 'data:image/png;base64,AA==',
  category: 'mail',
};
export const DEALS: BotTemplate = {
  id: DEALS_ID,
  version: '1.0.0',
  name: { en: 'Deal Radar', ru: 'Радар сделок' },
  description: { en: 'Shows quiet deals.', ru: 'Показывает затихшие сделки.' },
  avatar: 'data:image/png;base64,AA==',
  category: 'sales',
};

const SLOTS = 6;

function loaded<T>(data: Accessor<T>): Loadable<T> {
  return {
    data,
    loading: () => false,
    failure: () => undefined,
    retry: () => undefined,
  };
}

/**
 * The bot part of the service in memory: a plan names what is connected, a
 * template makes one bot however often it is installed, and a taken tag gets a
 * suffix. Records calls for assertions.
 */
export function createFakeBots(
  seed: { own?: OwnBot[]; installed?: TemplateBot[] } = {}
) {
  const [templates, setTemplates] = createSignal([INBOX, DEALS]);
  const [own, setOwn] = createSignal<OwnBot[]>(seed.own ?? []);
  const [installed, setInstalled] = createSignal(seed.installed ?? []);
  const [connected, setConnected] = createSignal<string[]>([]);
  const [taskDates, setTaskDates] = createSignal(true);
  const plans = new Map<string, { change: Change; botId?: string }>();
  const calls = {
    plan: [] as Change[],
    consent: [] as string[],
    apply: [] as string[],
    connect: [] as string[],
    update: [] as { botId: string; version: string; parts: BotPart[] }[],
  };
  const next: {
    apply?: 'lost' | 'refused';
    connect?: 'closed' | 'failed';
    update?: string;
  } = {};

  const [session, setSession] = createSignal(0);
  const bots: BotsSource = {
    session,
    timeZone: () => 'Europe/Moscow',
    taskDates,
    templates: () => loaded(templates),
    installed: () => loaded(installed),
    own: () => loaded(own),
    read: async (botId) => own().find(({ id }) => id === botId),
    async connect(app) {
      calls.connect.push(app);
      const outcome = next.connect ?? 'connected';
      next.connect = undefined;
      if (outcome === 'connected') setConnected((apps) => [...apps, app]);
      return outcome;
    },
    async update(botId, version, parts) {
      calls.update.push({ botId, version, parts });
      if (next.update) {
        const code = next.update;
        next.update = undefined;
        return err({ code, retryable: false });
      }
      setInstalled((all) =>
        all.map((bot) =>
          bot.botId === botId ? { ...bot, update: undefined } : bot
        )
      );
      return ok(undefined);
    },
  };

  function makePlan(profileId: string, change: Change): Plan {
    calls.plan.push(change);
    const planId = `bot-plan-${plans.size + 1}`;
    plans.set(planId, { change });
    const locale = change.bot?.locale ?? 'en';
    const template = templates().find(({ id }) => id === change.packageId);
    const apps = change.packageId === DEALS_ID ? ['hubspot'] : [];
    const missing = apps.filter((app) => !connected().includes(app));
    return {
      planId,
      profileId,
      digest: `sha256:${planId}`,
      changes: [change],
      consent: 'required',
      expiresAt: '2026-12-21T12:10:00Z',
      effect: {
        newDependencies: [],
        permissionsAdded: [],
        permissionsRemoved: [],
        widens: false,
        agentsAffected: 0,
        restart: 'none',
        dataKept: false,
        blockedBy: own().length >= SLOTS ? [{ code: 'bot_limit_reached' }] : [],
        bot: {
          name: template?.name[locale] ?? '',
          description: template?.description[locale] ?? '',
          handle: 'inbox',
          connections: apps.map((app) => ({
            app,
            connected: !missing.includes(app),
          })),
          automations: [
            {
              id: change.packageId === DEADLINE_ID ? 'on-due' : 'morning',
              name: 'Weekday morning summary',
              missingConnections: missing,
            },
          ],
        },
      },
    };
  }

  function create(planId: string) {
    const stored = plans.get(planId);
    if (!stored) throw new Error(`no plan ${planId}`);
    stored.botId ??= installed().find(
      ({ templateId, botId }) =>
        templateId === stored.change.packageId &&
        own().some((bot) => bot.id === botId)
    )?.botId;
    if (!stored.botId) {
      const { change } = stored;
      const template = templates().find(({ id }) => id === change.packageId);
      stored.botId = `bot-${own().length + 1}`;
      const bot = {
        id: stored.botId,
        name: template?.name[change.bot?.locale ?? 'en'] ?? '',
        handle: own().some(({ handle }) => handle === 'inbox')
          ? 'inbox-2'
          : 'inbox',
      };
      setOwn((all) => [...all, bot]);
      setInstalled((all) => [
        ...all,
        { botId: bot.id, templateId: change.packageId, withdrawn: false },
      ]);
    }
    return ok({ application: 'applied' as const, botId: stored.botId });
  }

  /** The package service, with installs of bot templates answered here. */
  function over(source: ExtensionsSource): ExtensionsSource {
    return {
      ...source,
      async plan(profileId, changes) {
        const [change] = changes;
        return change?.bot
          ? ok(makePlan(profileId, change))
          : source.plan(profileId, changes);
      },
      async consent(plan) {
        if (!plans.has(plan.planId)) return source.consent(plan);
        calls.consent.push(plan.digest);
        return ok(undefined);
      },
      async apply(plan) {
        if (!plans.has(plan.planId)) return source.apply(plan);
        calls.apply.push(plan.planId);
        const outcome = next.apply;
        next.apply = undefined;
        if (outcome === 'refused')
          return ok({ application: 'refused', code: 'plan_expired' });
        const made = create(plan.planId);
        return outcome === 'lost'
          ? err({ code: 'SERVER_ERROR', retryable: true })
          : made;
      },
      async operation(plan) {
        return plans.has(plan.planId)
          ? create(plan.planId)
          : source.operation(plan);
      },
    };
  }

  return {
    bots,
    over,
    calls,
    own,
    setOwn,
    setSession,
    setTemplates,
    setTaskDates,
    next,
  };
}
