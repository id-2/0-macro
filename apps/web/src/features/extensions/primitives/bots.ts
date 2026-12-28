import { fireAndForget } from '@core/util/fireAndForget';
import { err } from 'neverthrow';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  on,
  onCleanup,
} from 'solid-js';
import type {
  ExtensionsCapabilities,
  ExtensionsSource,
} from '../context/extensions-context';
import {
  type BotCategory,
  type BotPart,
  type BotShelf,
  type BotTemplate,
  type BotUpdateOffer,
  botShelves,
  type InstalledBot,
  installedBots,
  type OwnBot,
  partKey,
  waitsForTaskDate,
} from '../core/bots';
import type {
  BotPreview,
  ExtensionFailure,
  ExtensionProfile,
} from '../core/types';
import { createChangeFlow } from './change-flow';

export type BotListView =
  | { t: 'loading' }
  | { t: 'error'; failure: ExtensionFailure }
  | { t: 'empty' }
  | { t: 'no-match'; query: string }
  | { t: 'ready'; shelves: BotShelf[] };

/** What the screen that adds one bot shows. */
export type BotInstallView =
  | { t: 'none' }
  | { t: 'loading' }
  | { t: 'error'; failure: ExtensionFailure }
  /** The catalog does not offer this template, or no longer does. */
  | { t: 'withdrawn' }
  /** The person has bots made from it already; adding it again makes no other. */
  | { t: 'owned'; template: BotTemplate; bots: InstalledBot[] }
  | { t: 'planning'; template: BotTemplate }
  | { t: 'limit'; template: BotTemplate }
  | { t: 'review'; template: BotTemplate; bot: BotPreview }
  | { t: 'installing'; template: BotTemplate }
  | { t: 'opening'; template: BotTemplate }
  | { t: 'failed'; template: BotTemplate; code: string | undefined }
  /** The answer was lost; the bot may be there already. */
  | { t: 'unknown'; template: BotTemplate };

export type BotStore = {
  list: Accessor<BotListView>;
  category: Accessor<BotCategory | undefined>;
  setCategory(category: BotCategory | undefined): void;
  retry(): void;
  /** The person's bots made from the catalog. */
  installed: Accessor<InstalledBot[]>;
  /** Every bot that takes one of the person's slots. */
  own: Accessor<OwnBot[]>;
  install: Accessor<BotInstallView>;
  /** Whether an automation of the template on the screen waits for an event
   *  that isn't on for the person, so it would never run. */
  isHeldBack(automationId: string): boolean;
  /** Reads the plan again: after a failure, a freed slot or a new connection. */
  plan(): void;
  confirm(): Promise<void>;
  checkStatus(): Promise<void>;
  /** App being connected now. */
  connecting: Accessor<string | undefined>;
  /** App whose last attempt failed. */
  connectFailed: Accessor<string | undefined>;
  connect(app: string): Promise<void>;
  updates: BotUpdates;
};

export type BotUpdates = {
  isChosen(bot: InstalledBot, part: BotPart): boolean;
  choose(bot: InstalledBot, part: BotPart, chosen: boolean): void;
  saving: Accessor<string | undefined>;
  failure(botId: string): ExtensionFailure | undefined;
  /** Takes the chosen parts, or none of them. True when it was saved. */
  apply(bot: InstalledBot, choice: 'chosen' | 'none'): Promise<boolean>;
};

const LIMIT = 'bot_limit_reached';

/**
 * An apply whose answer may have been lost is asked about again, never planned
 * anew: only the same plan can say how it ended. Such a failure reads as
 * `unreachable`, so the flow offers to check.
 */
function askAgainWhenUnsure(
  source: ExtensionsSource
): Pick<ExtensionsSource, 'plan' | 'consent' | 'apply' | 'operation'> {
  const sure =
    (call: ExtensionsSource['apply']): ExtensionsSource['apply'] =>
    async (plan) => {
      const outcome = await call(plan);
      const unsure = outcome.isErr()
        ? outcome.error.retryable
        : outcome.value.application === 'unknown';
      return unsure ? err({ code: 'unreachable', retryable: true }) : outcome;
    };
  return {
    plan: source.plan,
    consent: source.consent,
    apply: sure(source.apply),
    operation: sure(source.operation),
  };
}

export function createBotStore(
  capabilities: ExtensionsCapabilities,
  input: {
    /** The template whose screen is open. */
    templateId: Accessor<string | undefined>;
    query: Accessor<string>;
    profiles: Accessor<ExtensionProfile[]>;
  },
  /** Told about a bot just created, to open it; its tag when it could be read. */
  onCreated: (bot: { id: string; name: string; handle?: string }) => void
): BotStore {
  const { bots, language } = capabilities;
  const templates = bots.templates();
  const fromTemplates = bots.installed();
  const own = bots.own();
  const [category, setCategory] = createSignal<BotCategory>();

  const installed = createMemo(() => {
    // An unavailable directory isn't evidence that an installation was deleted.
    const personal = own.data();
    const ids = personal && new Set(personal.map((bot) => bot.id));
    return installedBots(
      (fromTemplates.data() ?? []).filter((bot) => !ids || ids.has(bot.botId)),
      personal ?? [],
      templates.data() ?? [],
      language()
    );
  });

  const directoryFailure = () => own.failure() ?? fromTemplates.failure();

  const list = createMemo((): BotListView => {
    const all = templates.data();
    const failure = templates.failure() ?? directoryFailure();
    if (failure) return { t: 'error', failure };
    if (!all) return { t: 'loading' };
    const shelves = botShelves(all, input.query(), category());
    if (shelves.length > 0) return { t: 'ready', shelves };
    const query = input.query().trim();
    return query ? { t: 'no-match', query } : { t: 'empty' };
  });

  const template = createMemo(() =>
    templates.data()?.find(({ id }) => id === input.templateId())
  );
  // A bot belongs to one person, whatever profile the other tabs manage.
  const profileId = createMemo(() => {
    const personal = input.profiles().filter((p) => p.kind === 'personal');
    return (personal.find((p) => p.isDefault) ?? personal[0])?.id;
  });
  const flow = createChangeFlow(
    askAgainWhenUnsure(capabilities.source),
    profileId
  );
  onCleanup(() => flow.close());

  function plan() {
    const open = template();
    if (!open) return;
    fireAndForget(
      flow.start({
        kind: 'install',
        packageId: open.id,
        bot: {
          locale: language() === 'ru' ? 'ru' : 'en',
          timezone: bots.timeZone(),
        },
      }),
      'extensions'
    );
  }

  // The screen always shows a plan made for it: for this template, language
  // and zone. A plan already confirmed is left to finish.
  const planFor = createMemo(() =>
    template() && profileId() && bots.session() !== undefined
      ? [
          JSON.stringify([bots.session(), template()?.id]),
          profileId(),
          language(),
          bots.timeZone(),
        ].join('\n')
      : undefined
  );
  createEffect(
    on(planFor, (wanted, previous) => {
      const changedOwnerOrTemplate =
        wanted?.split('\n')[0] !== previous?.split('\n')[0];
      if (flow.phase().t === 'applying' && !changedOwnerOrTemplate) return;
      flow.close();
      if (wanted) plan();
    })
  );

  const install = createMemo((): BotInstallView => {
    if (!input.templateId()) return { t: 'none' };
    const open = template();
    if (!open) {
      if (templates.data()) return { t: 'withdrawn' };
      const failure = templates.failure();
      return failure ? { t: 'error', failure } : { t: 'loading' };
    }
    const phase = flow.phase();
    const owned = installed().filter((bot) => bot.templateId === open.id);
    // Not while a plan is carried out: the bot it makes is opened when it ends.
    const undecided =
      phase.t === 'closed' || phase.t === 'planning' || phase.t === 'review';
    if (owned.length > 0 && undecided)
      return { t: 'owned', template: open, bots: owned };
    if (undecided) {
      const failure = directoryFailure();
      if (failure) return { t: 'error', failure };
      if (!own.data() || !fromTemplates.data()) return { t: 'loading' };
    }
    switch (phase.t) {
      case 'closed':
      case 'planning':
        return { t: 'planning', template: open };
      case 'review': {
        const [blocked] = phase.plan.effect.blockedBy;
        if (blocked?.code === LIMIT) return { t: 'limit', template: open };
        if (blocked || !phase.plan.effect.bot)
          return { t: 'failed', template: open, code: blocked?.code };
        return { t: 'review', template: open, bot: phase.plan.effect.bot };
      }
      case 'applying':
        return { t: 'installing', template: open };
      case 'unknown':
        return { t: 'unknown', template: open };
      case 'failed':
        return phase.failure.code === LIMIT
          ? { t: 'limit', template: open }
          : { t: 'failed', template: open, code: phase.failure.code };
      case 'done': {
        const { application, code } = phase.outcome;
        if (application === 'applied' && phase.outcome.botId)
          return { t: 'opening', template: open };
        return code === LIMIT
          ? { t: 'limit', template: open }
          : { t: 'failed', template: open, code };
      }
    }
  });

  let latestCompletion = 0;

  /** Only open the result of this apply or status check. */
  async function openCreated(run: () => Promise<void>, name: string) {
    const request = ++latestCompletion;
    const session = bots.session();
    const current = () =>
      request === latestCompletion && session === bots.session();
    await run();
    if (!current()) return;
    const phase = flow.phase();
    if (phase.t !== 'done' || phase.outcome.application !== 'applied') return;
    const id = phase.outcome.botId;
    if (!id) return;
    const saved = await bots.read(id);
    if (!current() || flow.phase() !== phase) return;
    onCreated({ id, name: saved?.name ?? name, handle: saved?.handle });
  }

  async function confirm() {
    const view = install();
    if (view.t !== 'review') return;
    // The button is the consent: the screen lists all that the bot gets.
    flow.setConsent(true);
    await openCreated(flow.confirm, view.bot.name);
  }

  async function checkStatus() {
    const view = install();
    if (view.t !== 'unknown') return;
    await openCreated(
      flow.checkStatus,
      view.template.name[language()] ?? view.template.name.en
    );
  }

  const [connecting, setConnecting] = createSignal<string>();
  const [connectFailed, setConnectFailed] = createSignal<string>();
  async function connect(app: string) {
    if (connecting()) return;
    setConnecting(app);
    setConnectFailed(undefined);
    const outcome = await bots.connect(app);
    setConnecting(undefined);
    if (outcome === 'failed') setConnectFailed(app);
    // The plan names what is connected, so it is stale now.
    if (outcome === 'connected' && flow.phase().t === 'review') plan();
  }

  return {
    list,
    category,
    setCategory,
    retry() {
      if (templates.failure()) templates.retry();
      if (own.failure()) own.retry();
      if (fromTemplates.failure()) fromTemplates.retry();
    },
    installed,
    own: () => own.data() ?? [],
    install,
    isHeldBack: (automationId) =>
      !bots.taskDates() &&
      waitsForTaskDate(input.templateId() ?? '', automationId),
    plan,
    confirm,
    checkStatus,
    connecting,
    connectFailed,
    connect,
    updates: createBotUpdates(capabilities),
  };
}

function createBotUpdates({ bots }: ExtensionsCapabilities): BotUpdates {
  // Only what the person clicked; the rest follows the offer.
  const [clicked, setClicked] = createSignal<Record<string, boolean>>({});
  const [saving, setSaving] = createSignal<string>();
  const [failed, setFailed] = createSignal<{
    botId: string;
    failure: ExtensionFailure;
  }>();

  const key = (bot: InstalledBot, part: BotPart) =>
    [bot.botId, bot.update?.version, partKey(part)].join('\n');
  const offerOf = (update: BotUpdateOffer | undefined, part: BotPart) =>
    update?.parts.find((offer) => partKey(offer.part) === partKey(part));
  const isChosen = (bot: InstalledBot, part: BotPart) =>
    clicked()[key(bot, part)] ??
    offerOf(bot.update, part)?.preselected ??
    false;

  return {
    isChosen,
    choose: (bot, part, chosen) =>
      setClicked((current) => ({ ...current, [key(bot, part)]: chosen })),
    saving,
    failure: (botId) =>
      failed()?.botId === botId ? failed()?.failure : undefined,
    async apply(bot, choice) {
      const { update } = bot;
      if (!update || saving()) return false;
      const parts =
        choice === 'none'
          ? []
          : update.parts
              .map((offer) => offer.part)
              .filter((part) => isChosen(bot, part));
      setSaving(bot.botId);
      setFailed(undefined);
      const saved = await bots.update(bot.botId, update.version, parts);
      setSaving(undefined);
      if (saved.isErr()) setFailed({ botId: bot.botId, failure: saved.error });
      return saved.isOk();
    },
  };
}
