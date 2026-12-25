import type { CombinedError } from '@urql/core';
import {
  type ChannelTabItem,
  type ChannelTabKind,
  ChannelTabRefusedError,
  type ChannelTabsApiAdapter,
  type CreateChannelTabPayload,
} from '../components/ChannelTabsBar';

type GraphqlClientLike = {
  mutation: (
    query: string,
    variables: Record<string, unknown>
  ) => {
    toPromise: () => Promise<{
      data?: Record<string, unknown>;
      error?: CombinedError;
    }>;
  };
  query: (
    query: string,
    variables: Record<string, unknown>
  ) => {
    toPromise: () => Promise<{
      data?: Record<string, unknown>;
      error?: CombinedError;
    }>;
  };
};

const LIST_CHANNEL_TABS_QUERY = `
  query ChannelTabs($channelId: ID!) {
    channelTabs(channelId: $channelId) {
      id
      kind
      title
      targetEntityId
      targetUrl
    }
  }
`;

const CREATE_CHANNEL_TAB_MUTATION = `
  mutation CreateChannelTab($input: CreateChannelTabInput!) {
    createChannelTab(input: $input) {
      id
      kind
      title
      targetEntityId
      targetUrl
    }
  }
`;

const REORDER_CHANNEL_TABS_MUTATION = `
  mutation ReorderChannelTabs($input: ReorderChannelTabsInput!) {
    reorderChannelTabs(input: $input) {
      id
    }
  }
`;

const DELETE_CHANNEL_TAB_MUTATION = `
  mutation DeleteChannelTab($channelId: ID!, $tabId: ID!) {
    deleteChannelTab(channelId: $channelId, tabId: $tabId)
  }
`;

/** Throws when the server refused the change; other failures stay local-first. */
function throwIfRefused(error: CombinedError | undefined) {
  if (error?.graphQLErrors.some((e) => e.extensions?.code === 'FORBIDDEN')) {
    throw new ChannelTabRefusedError();
  }
}

function mapRemoteTab(raw: Record<string, unknown>): ChannelTabItem {
  const kind = String(raw.kind ?? 'document') as ChannelTabKind;
  return {
    id: String(raw.id ?? ''),
    kind,
    title: String(raw.title ?? ''),
    targetEntityId: raw.targetEntityId ? String(raw.targetEntityId) : undefined,
    targetUrl: raw.targetUrl ? String(raw.targetUrl) : undefined,
    builtin: kind === 'chat' || kind === 'files' || kind === 'tasks',
  };
}

/**
 * GraphQL-backed adapter for `ChannelTabsBar`.
 * When `client` is unavailable or returns an error, `ChannelTabsBar` keeps its
 * local `usePreference` cache so offline/local workflows remain uninterrupted.
 */
export function createChannelTabsApiAdapter(
  getClient: () => GraphqlClientLike | undefined
): ChannelTabsApiAdapter & {
  listTabs: (channelId: string) => Promise<ChannelTabItem[] | undefined>;
} {
  return {
    async listTabs(channelId) {
      const client = getClient();
      if (!client) return undefined;
      try {
        const result = await client
          .query(LIST_CHANNEL_TABS_QUERY, { channelId })
          .toPromise();
        if (result.error || !Array.isArray(result.data?.channelTabs)) {
          return undefined;
        }
        return (result.data.channelTabs as Record<string, unknown>[]).map(
          mapRemoteTab
        );
      } catch {
        return undefined;
      }
    },

    async createTab(payload: CreateChannelTabPayload) {
      const client = getClient();
      if (!client) {
        throw new Error('Channel tabs GraphQL client unavailable');
      }
      const result = await client
        .mutation(CREATE_CHANNEL_TAB_MUTATION, { input: payload })
        .toPromise();
      throwIfRefused(result.error);
      if (result.error || !result.data?.createChannelTab) {
        throw new Error('Failed to create channel tab on server');
      }
      return mapRemoteTab(
        result.data.createChannelTab as Record<string, unknown>
      );
    },

    async reorderTabs(channelId: string, orderedIds: string[]) {
      const client = getClient();
      if (!client) return;
      const result = await client
        .mutation(REORDER_CHANNEL_TABS_MUTATION, {
          input: { channelId, orderedIds },
        })
        .toPromise();
      throwIfRefused(result.error);
    },

    async deleteTab(channelId: string, tabId: string) {
      const client = getClient();
      if (!client) return;
      const result = await client
        .mutation(DELETE_CHANNEL_TAB_MUTATION, { channelId, tabId })
        .toPromise();
      throwIfRefused(result.error);
    },
  };
}
