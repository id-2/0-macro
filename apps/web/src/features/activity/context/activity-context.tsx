import { displayAgentSessionTitle } from '@app/lib/i18n';
import { EntityIcon as CoreEntityIcon } from '@core/component/EntityIcon';
import { useChannelName } from '@core/context/channels';
import { useUserId } from '@core/context/user';
import { tryRoxId, useDisplayName } from '@core/user';
import { useAllProperties } from '@property/editor/hooks/useAllProperties';
import { usePropertyEntityDisplay } from '@property/hooks';
import type { PropertyDefinitionDomain } from '@property/types';
import { useAgentSessionMentionPreview } from '@queries/agent-session/mentions';
import { useBotsQuery } from '@queries/bots/bots';
import {
  firstPartyBotName,
  getBotDisplayName,
} from '@queries/messages/message-sender';
import { useDatabasesQuery } from '@queries/storage/databases';
import { useFormDetailQuery } from '@queries/storage/forms';
import { getGraphqlSoupClient } from '@service-storage/graphql-soup';
import type { Client } from '@urql/core';
import {
  type Accessor,
  createContext,
  getOwner,
  type JSX,
  runWithOwner,
  untrack,
  useContext,
} from 'solid-js';
import type {
  ActivityDisplayEntityType,
  ActivityEntityType,
} from '../core/event';

/** Resolved display for one referenced entity: name, icon, and link target. */
export type EntityDisplay = {
  /** Authorized native project target; projects have no document block. */
  nativeProjectId?: Accessor<string | undefined>;
  name: Accessor<string>;
  icon: Accessor<JSX.Element>;
  isLoading: Accessor<boolean>;
  /** Whether the item could be read; absent when the source cannot tell. */
  isAvailable?: Accessor<boolean>;
  /** Whether the lookup itself failed, so nothing is known about the item. */
  loadFailed?: Accessor<boolean>;
  blockOrFileType: Accessor<string | null>;
  linkParams: Accessor<Record<string, string> | undefined>;
};

/** What a row asks its host to open. The host decides how. */
export type OpenEntityTarget = {
  block: string;
  id: string;
  params?: Record<string, string>;
  newSplit: boolean;
};

/**
 * The ambient capabilities activity reads the same way on every surface.
 * Production resolves them from the app below; tests swap them through
 * `ActivityContextProvider`. Per-surface policy (what a click opens) is a
 * callback prop, not a context field. No file under `queries/`,
 * `primitives/`, `components/`, or `views/` imports these capabilities
 * directly.
 */
export type ActivityContext = {
  /** GraphQL client for the activity queries. */
  graphql: Accessor<Client>;
  /** The signed-in user, so their own rows read "You". */
  currentUserId: Accessor<string>;
  /**
   * Display name for a user actor id. Resolves to `undefined` when the id
   * is not a user, `''` while loading, else the name.
   */
  displayName: (actorId: Accessor<string>) => Accessor<string | undefined>;
  /**
   * Display name for a bot by bare UUID. First-party bots resolve at once
   * from constants; team bots resolve from the bots list, `undefined` while
   * it loads, `Bot` when the list does not know the id or failed to load.
   */
  botName: (botId: Accessor<string>) => Accessor<string | undefined>;
  /**
   * Whether rows about this kind of entity show at all. Reactive: a kind
   * behind a rollout appears once its flag resolves on.
   */
  entityTypeShown: (entityType: ActivityEntityType) => boolean;
  /** Name, icon, and link target for a referenced entity. */
  entityDisplay: (
    entityId: Accessor<string>,
    entityType: Accessor<ActivityDisplayEntityType>
  ) => EntityDisplay;
  /** The property definition behind a property-changed row, when known. */
  propertyDefinition: (
    propertyId: Accessor<string | undefined>
  ) => Accessor<PropertyDefinitionDomain | undefined>;
};

const ActivityContextValue = createContext<ActivityContext>();

/** Test seam. Production never mounts this; `useActivityContext` falls back to the app. */
export const ActivityContextProvider = ActivityContextValue.Provider;

export function useActivityContext(): ActivityContext {
  return useContext(ActivityContextValue) ?? appActivityContext();
}

function appActivityContext(): ActivityContext {
  const userId = useUserId();
  // One bots subscription per consumer, made under the consumer's owner the
  // first time a bot row asks for a name and reused after that, so it is not
  // rebuilt each time a recycled row changes actor and user-only surfaces
  // never fetch the list at all.
  const owner = getOwner();
  let bots: ReturnType<typeof useBotsQuery> | undefined;
  const botsQuery = () => (bots ??= runWithOwner(owner, useBotsQuery));
  // Database names come from one list subscription, made the same way.
  let databases: DatabasesQuery | undefined;
  const databasesQuery = () =>
    (databases ??= runWithOwner(owner, useDatabasesQuery));
  return {
    graphql: () => getGraphqlSoupClient(),
    currentUserId: () => userId() ?? '',
    displayName: (actorId) => {
      const id = tryRoxId(actorId());
      if (!id) return () => undefined;
      const [name] = useDisplayName(id, { emailFallback: 'local-part' });
      return name;
    },
    botName: (botId) => () => {
      const id = botId();
      const firstParty = firstPartyBotName(id);
      if (firstParty) return firstParty;
      const list = botsQuery();
      if (!list || list.isPending) return undefined;
      return getBotDisplayName(`bot|${id}`, undefined, list.data ?? []);
    },
    entityTypeShown: () => true,
    entityDisplay: (entityId, entityType) => {
      const type = entityType();
      if (type === 'DATABASE') {
        return databaseEntityDisplay(entityId, databasesQuery);
      }
      if (type === 'FORM') return formEntityDisplay(entityId);
      if (type === 'AGENT_SESSION') return agentSessionEntityDisplay(entityId);
      return propertyEntityDisplay(entityId, type);
    },
    propertyDefinition: (propertyId) => {
      const definitions = useAllProperties();
      return () => {
        const id = propertyId();
        return id ? definitions().find((def) => def.id === id) : undefined;
      };
    },
  };
}

/** Kinds whose name comes from a preview that says whether it could be read. */
const PREVIEWED_KINDS = new Set<ActivityDisplayEntityType>([
  'DOCUMENT',
  'PROJECT',
  'CHAT',
  'THREAD',
  'COMPANY',
  'CONTACT',
]);

function propertyEntityDisplay(
  entityId: Accessor<string>,
  type: Exclude<
    ActivityDisplayEntityType,
    'DATABASE' | 'FORM' | 'AGENT_SESSION'
  >
): EntityDisplay {
  const display = usePropertyEntityDisplay(entityId, () => type);
  if (type === 'INITIATIVE') {
    return {
      ...display,
      isAvailable: () => display.nativeProjectId() !== undefined,
    };
  }
  if (type === 'CHANNEL') {
    const channelName = useChannelName(entityId());
    return {
      ...display,
      name: () => channelName() ?? '',
      isAvailable: () => display.hasPreviewAccess() || Boolean(channelName()),
    };
  }
  return PREVIEWED_KINDS.has(type)
    ? { ...display, isAvailable: display.hasPreviewAccess }
    : display;
}

/** A form's name from its own detail, which any respondent can read. */
function formEntityDisplay(entityId: Accessor<string>): EntityDisplay {
  const detail = useFormDetailQuery(entityId);
  return {
    name: () => {
      if (detail.isPending) return '';
      return detail.isSuccess ? detail.data.form.name : '';
    },
    icon: () => <CoreEntityIcon targetType="form" size="xs" />,
    isLoading: () => detail.isPending,
    isAvailable: () => !detail.isPending && detail.isSuccess,
    blockOrFileType: () => 'form',
    linkParams: () => undefined,
  };
}

/** A session's title from the preview its mentions read, which checks access. */
function agentSessionEntityDisplay(entityId: Accessor<string>): EntityDisplay {
  // Rows build their display in a memo, and the preview reads its own result
  // while mounting. Tracked there, each result would mount the preview again.
  const preview = untrack(() =>
    useAgentSessionMentionPreview(entityId, () => true)
  );
  const session = () => {
    const current = preview.isSuccess ? preview.data : undefined;
    return current?.access === 'access' ? current.data : undefined;
  };
  return {
    name: () => {
      const current = session();
      return current ? displayAgentSessionTitle(current.name) : '';
    },
    icon: () => <CoreEntityIcon targetType="agent" size="xs" />,
    isLoading: () => !preview.isSuccess && !preview.isError,
    isAvailable: () => session() !== undefined,
    loadFailed: () => preview.isError,
    blockOrFileType: () => 'agent',
    linkParams: () => undefined,
  };
}

type DatabasesQuery = ReturnType<typeof useDatabasesQuery>;

function databaseEntityDisplay(
  entityId: Accessor<string>,
  databasesQuery: () => DatabasesQuery | undefined
): EntityDisplay {
  const isLoading = () => databasesQuery()?.isPending ?? true;
  const listed = () => {
    const list = databasesQuery();
    if (!list || list.isPending || !list.isSuccess) return undefined;
    const id = entityId();
    return list.data.find((entry) => entry.database.id === id);
  };
  return {
    name: () => listed()?.database.name ?? '',
    icon: () => <CoreEntityIcon targetType="database" size="xs" />,
    isLoading,
    isAvailable: () => listed() !== undefined,
    loadFailed: () => databasesQuery()?.isError === true,
    blockOrFileType: () => 'database',
    linkParams: () => undefined,
  };
}
