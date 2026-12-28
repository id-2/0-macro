import { useDefaultTimeZone } from '@app/features/calendar-time-zone/calendar-time-zone';
import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { enableTaskDateTriggers } from '@core/constant/featureFlags';
import { useUserId } from '@core/context/user';
import {
  type AgentWithHarnessId,
  useAgentsQuery,
} from '@queries/agents/agents';
import {
  assertQueryAccount,
  type QueryAccount,
} from '@queries/auth/account-scope';
import { useQueryAccount } from '@queries/auth/use-query-account';
import { appConnectorKey } from '@queries/connectors';
import { connectConnector } from '@queries/connectors/connect';
import type {
  ExtensionsClient,
  ExtensionTransport,
} from '@queries/extensions/client';
import { selectedPersonalProfile } from '@queries/extensions/effective-set';
import {
  catalogQueryOptions,
  profilesQueryOptions,
  unwrap,
} from '@queries/extensions/queries';
import type { CatalogItemDto } from '@queries/extensions/types';
import { storageServiceClient } from '@service-storage/client';
import type { ExtensionBotTemplateCard } from '@service-storage/generated/schemas/extensionBotTemplateCard';
import { queryOptions, useQuery } from '@tanstack/solid-query';
import { ok } from 'neverthrow';
import type { BotsSource } from '../context/extensions-context';
import {
  type BotPart,
  type BotTemplate,
  botCategory,
  type OwnBot,
  type TemplateBot,
} from '../core/bots';
import { invalidateBots, TEMPLATE_BOTS_KEY } from './bot-cache';
import { loadable, settle } from './source';

/** `GET /extensions/bots`: `ExtensionTemplateBot` rows. */
export type TemplateBotDto = {
  botId: string;
  templateId: string;
  version: string;
  withdrawn: boolean;
  update?: {
    version: string;
    parts: {
      part: BotPart;
      added: boolean;
      changedByOwner: boolean;
      preselected: boolean;
      instructions?: string;
      skills?: string[];
      automation?: { name: string; prompt: string };
    }[];
  } | null;
};

/** Catalog rows that are bot templates the person can add. */
export function toTemplates(
  items: readonly (CatalogItemDto & {
    bot?: ExtensionBotTemplateCard | null;
  })[]
): BotTemplate[] {
  return items.flatMap((item) =>
    item.bot && !item.revoked
      ? [
          {
            id: item.packageId,
            version: item.latestVersion,
            name: { en: item.bot.name.en, ru: item.bot.name.ru },
            description: {
              en: item.bot.description.en,
              ru: item.bot.description.ru,
            },
            avatar: item.bot.avatar,
            category: botCategory(item.categories[0]),
          },
        ]
      : []
  );
}

export function toTemplateBots(rows: readonly TemplateBotDto[]): TemplateBot[] {
  return rows.map((row) => ({
    botId: row.botId,
    templateId: row.templateId,
    withdrawn: row.withdrawn,
    update: row.update
      ? {
          version: row.update.version,
          parts: row.update.parts.map((offer) => ({
            part: offer.part,
            added: offer.added,
            changedByOwner: offer.changedByOwner,
            preselected: offer.preselected,
            automationName: offer.automation?.name,
            text: offer.instructions ?? offer.automation?.prompt,
          })),
        }
      : undefined,
  }));
}

function toOwnBot({ bot }: AgentWithHarnessId): OwnBot {
  return {
    id: bot.id,
    name: bot.name,
    handle: bot.handle,
    avatarUrl: bot.avatar_url ?? undefined,
  };
}

export function isOwnBot(
  agent: AgentWithHarnessId,
  userId: string | undefined
): boolean {
  const { owner } = agent.bot;
  return (
    agent.personal === true &&
    owner?.type === 'user' &&
    owner.user_id === userId
  );
}

function templateBotsQueryOptions(
  send: ExtensionTransport,
  owner: QueryAccount | undefined
) {
  return queryOptions({
    queryKey: [...TEMPLATE_BOTS_KEY, owner?.userId, owner?.session],
    enabled: !!owner,
    queryFn: async ({ signal }) => {
      assertQueryAccount(owner);
      const rows = await unwrap(send({ method: 'GET', path: '/bots', signal }));
      assertQueryAccount(owner);
      return rows;
    },
  });
}

/** The bots the viewer installed from templates. */
export function useTemplateBotsQuery(send: ExtensionTransport) {
  const account = useQueryAccount();
  return useQuery(() => templateBotsQueryOptions(send, account()));
}

/** Creates its queries under the owner that calls it. */
export function createBotsSource(
  client: ExtensionsClient,
  send: ExtensionTransport
): BotsSource {
  const userId = useUserId();
  const owner = useQueryAccount();
  const timeZone = useDefaultTimeZone();
  const taskDates = useFeatureFlag(enableTaskDateTriggers);

  return {
    session: () => owner()?.session,
    timeZone,
    // Unknown is not off: nothing is said until the flag is read.
    taskDates: () => taskDates().enabled || taskDates().loading,
    templates() {
      const profiles = useQuery(() => profilesQueryOptions(client));
      const profileId = () =>
        selectedPersonalProfile(profiles.data ?? [])?.profileId;
      const catalog = useQuery(() => ({
        ...catalogQueryOptions(client, profileId() ?? '', {}),
        enabled: profileId() !== undefined,
      }));
      const templates = loadable(
        catalog,
        () => true,
        (view) => toTemplates(view.page.items)
      );
      const failedProfiles = loadable(
        profiles,
        () => true,
        () => undefined
      );
      return {
        ...templates,
        failure: () => templates.failure() ?? failedProfiles.failure(),
        retry: () => {
          if (failedProfiles.failure()) failedProfiles.retry();
          else templates.retry();
        },
      };
    },
    installed() {
      const query = useTemplateBotsQuery(send);
      return loadable(
        query,
        () => true,
        (rows) => toTemplateBots(rows as TemplateBotDto[])
      );
    },
    own() {
      const query = useAgentsQuery();
      return loadable(
        query,
        () => true,
        (agents) =>
          agents.filter((agent) => isOwnBot(agent, userId())).map(toOwnBot)
      );
    },
    async read(botId) {
      const agents = await storageServiceClient.getAgents();
      if (agents.isErr()) return undefined;
      const agent = agents.value.find(({ bot }) => bot.id === botId);
      return agent && isOwnBot(agent, userId()) ? toOwnBot(agent) : undefined;
    },
    async update(botId, version, parts) {
      const result = await settle(
        send({
          method: 'POST',
          path: `/bots/${encodeURIComponent(botId)}/update`,
          body: { version, parts },
        }),
        () => undefined
      );
      // Refused or not, the offer may have changed: read it again.
      await invalidateBots();
      return result.isOk() ? ok(undefined) : result;
    },
    connect: (app) =>
      connectConnector({ key: appConnectorKey(app) }).catch(
        () => 'failed' as const
      ),
  };
}
