import { useConnectCalendar } from '@app/features/calendar/hooks/use-connect-calendar';
import { useDefaultTimeZone } from '@app/features/calendar-time-zone/calendar-time-zone';
import { appName, type BotTemplate } from '@app/features/extensions/core/bots';
import { extensionsPath } from '@app/features/extensions/core/route';
import { TEMPLATE_BOTS_KEY } from '@app/features/extensions/queries/bot-cache';
import {
  isOwnBot,
  type TemplateBotDto,
  toTemplates,
} from '@app/features/extensions/queries/bots';
import { draftToCreateBody } from '@app/features/routines/queries/routine-draft';
import {
  useCreateScheduleMutation,
  useSchedulesQuery,
} from '@app/features/routines/queries/schedules';
import { routineContent } from '@app/features/routines/routine-navigation';
import { useConnectInbox } from '@app/features/settings/Email';
import { t } from '@app/lib/i18n';
import { useNavigate } from '@app/lib/split-router';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { toast } from '@core/component/Toast/Toast';
import { useUserId } from '@core/context/user';
import { fireAndForget } from '@core/util/fireAndForget';
import { useAgentsQuery } from '@queries/agents/agents';
import { appConnectorKey, useConnectors } from '@queries/connectors';
import { connectConnector } from '@queries/connectors/connect';
import { useEmailLinksQuery } from '@queries/email/link';
import {
  documentStorageTransport,
  extensionsClient,
} from '@queries/extensions/client';
import { selectedPersonalProfile } from '@queries/extensions/effective-set';
import {
  catalogQueryOptions,
  profilesQueryOptions,
  unwrap,
} from '@queries/extensions/queries';
import { queryReadyGate } from '@queries/gate';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { match } from 'ts-pattern';
import { findProfileBot } from '../core/profile-bot';
import { automationDraft } from './automation-draft';
import type { AutomationScenario, ScenarioApp, ScenarioNeed } from './catalog';
import {
  type KnownServices,
  knownServices,
  type LibraryInput,
} from './library';

function useKnownServices(): Accessor<KnownServices> {
  const links = useEmailLinksQuery();
  const connectors = useConnectors();

  return createMemo(() =>
    knownServices(
      queryReadyGate(links) ? links.data.links : undefined,
      connectors.ready() ? connectors.connectedApps() : undefined
    )
  );
}

function templateBotsQueryOptions() {
  return queryOptions({
    queryKey: TEMPLATE_BOTS_KEY,
    queryFn: ({ signal }) =>
      unwrap(
        documentStorageTransport({ method: 'GET', path: '/bots', signal })
      ),
  });
}

/** The catalog's bots. Every read is gated, so a slow or failed one leaves the
 *  bots out instead of suspending the chat. */
function useCatalogBots() {
  const profiles = useQuery(() => profilesQueryOptions(extensionsClient));
  const profileId = () =>
    queryReadyGate(profiles)
      ? selectedPersonalProfile(profiles.data)?.profileId
      : undefined;
  const catalog = useQuery(() => ({
    ...catalogQueryOptions(extensionsClient, profileId() ?? '', {}),
    enabled: profileId() !== undefined,
  }));
  const added = useQuery(templateBotsQueryOptions);

  return {
    templates: createMemo((): BotTemplate[] | undefined =>
      queryReadyGate(catalog) ? toTemplates(catalog.data.page.items) : undefined
    ),
    addedIds: createMemo((): string[] =>
      queryReadyGate(added)
        ? (added.data as TemplateBotDto[]).map((bot) => bot.templateId)
        : []
    ),
  };
}

export function serviceName(need: ScenarioNeed): string {
  return match(need)
    .with('mail', () => t('botScenarios.service_mail'))
    .with('calendar', () => t('botScenarios.service_calendar'))
    .with('google_drive', 'linear', appName)
    .exhaustive();
}

function useConnectNeed(): (need: ScenarioNeed) => void {
  const connectInbox = useConnectInbox();
  const connectCalendar = useConnectCalendar();

  const connectApp = async (app: ScenarioApp) => {
    try {
      await connectConnector({ key: appConnectorKey(app) });
    } catch {
      toast.failure(
        t('botScenarios.connectFailed', { service: serviceName(app) })
      );
    }
  };

  return (need) =>
    match(need)
      .with('mail', () => connectInbox())
      .with('calendar', () => fireAndForget(connectCalendar(), 'bot-scenarios'))
      .with('google_drive', 'linear', (app) =>
        fireAndForget(connectApp(app), 'bot-scenarios')
      )
      .exhaustive();
}

/** Makes a scenario's automation once and opens it where it is tried out. */
function useSetUpAutomation(botId: Accessor<string>) {
  const { replaceSplit } = useSplitLayout();
  const timeZone = useDefaultTimeZone();
  const schedules = useSchedulesQuery(() => true, false);
  const creating = useCreateScheduleMutation();
  const [pendingId, setPendingId] = createSignal<string>();

  const open = (automationId: string) =>
    replaceSplit({ content: routineContent(automationId) });

  const setUp = (scenario: AutomationScenario) => {
    if (creating.isPending) return;
    const name = t(`botScenarios.automation_${scenario.id}`);
    // The chat is still empty after coming back from the draft: choosing the
    // same scenario again returns to it instead of making a second one.
    const made = queryReadyGate(schedules)
      ? schedules.data.find(
          (one) => one.bot?.bot_id === botId() && one.name === name
        )
      : undefined;
    if (made?.id) {
      open(made.id);
      return;
    }

    const draft = automationDraft(scenario, {
      botId: botId(),
      timeZone: timeZone(),
      name,
      description: t(`botScenarios.automation_${scenario.id}_about`),
      prompt: t(`botScenarios.automation_${scenario.id}_prompt`),
    });
    setPendingId(scenario.id);
    // These run only while the library is still on screen, so an answer that
    // comes after the person left does not take them anywhere.
    creating.mutate(
      { body: draftToCreateBody(draft) },
      {
        onSuccess: (created) => {
          if (created.id) open(created.id);
        },
        onError: () => toast.failure(t('botScenarios.createFailed')),
      }
    );
  };

  return {
    setUp,
    pendingId: () => (creating.isPending ? pendingId() : undefined),
  };
}

/** What the library of the viewer's bot shows, and what its buttons do. */
export function useScenarioSource(botId: Accessor<string>) {
  const userId = useUserId();
  const navigate = useNavigate();
  const agents = useAgentsQuery();
  const saved = createMemo(() => (queryReadyGate(agents) ? agents.data : []));
  const services = useKnownServices();
  const catalog = useCatalogBots();
  const automation = useSetUpAutomation(botId);

  return {
    /** Undefined for a bot that isn't the viewer's personal bot. */
    bot: createMemo(() => findProfileBot(saved(), userId(), botId())),
    // No service returns the job title stored with the profile, so it stays
    // unknown and the order follows what is connected.
    library: createMemo(
      (): LibraryInput => ({
        services: services(),
        offeredBots: catalog.templates()?.map((template) => template.id),
        addedBots: catalog.addedIds(),
        botCount: saved().filter((agent) => isOwnBot(agent, userId())).length,
      })
    ),
    template: (templateId: string) =>
      catalog.templates()?.find((template) => template.id === templateId),
    connect: useConnectNeed(),
    setUp: automation.setUp,
    pendingId: automation.pendingId,
    openTemplate: (templateId: string) =>
      fireAndForget(
        Promise.resolve(navigate(extensionsPath('bots', templateId))),
        'bot-scenarios'
      ),
  };
}
