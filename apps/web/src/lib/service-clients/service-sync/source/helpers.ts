import { isFeatureEnabled, syncViaGateway } from '@core/constant/featureFlags';
import { SYNC_SERVICE_HOSTS } from '@core/constant/servers';
import { cachedUserId } from '@queries/auth/cached-user-id';
import type {
  InitialSync,
  LiveSyncSource,
  SyncError,
  TimeoutError,
} from '@rox-one/collaboration/collab/source';
import { SyncRouterTransport } from '@rox-one/collaboration/sync-service/router';
import {
  createSyncSocket,
  type SyncSocket,
  type SyncWebsocket,
} from '@rox-one/collaboration/sync-service/socket';
import {
  mapToSyncStatus,
  SyncServiceSource,
} from '@rox-one/collaboration/sync-service/source';
import type { UrlResolver } from '@rox-one/collaboration/websocket';
import { createWebsocketStateSignal } from '@rox-one/collaboration/websocket/solid/state-signal';
import type { Span } from '@rox-one/observability';
import { storageServiceClient } from '@service-storage/client';
import { decodeJwt } from 'jose';
import type { ResultAsync } from 'neverthrow';
import { resolveSyncRouterWsUrl } from '../websocket-url';
import type { DocumentSyncAuthorization } from './authorization';
import { guardDocumentSyncSource } from './guarded-source';

const SYNC_SERVICE_WS_URL = `${SYNC_SERVICE_HOSTS['ws']}/document`;

/** Fetches a fresh sync-service connection token, or undefined on failure. */
type GetToken = () => Promise<string | undefined>;

/** The account a connection token was issued to, when it names one. */
function tokenAccount(token: string): string | undefined {
  try {
    const { user_id } = decodeJwt(token);
    return typeof user_id === 'string' ? user_id : undefined;
  } catch {
    // Not ours to judge: the sync service verifies every token.
    return undefined;
  }
}

/**
 * The server credits every edit on a connection to its token's account, and a
 * token goes to whoever the browser's cookies name now. Someone else may have
 * signed in since the edits were made, so a connection takes only tokens of
 * `account`, whose edits it sends; others stay stored for their author. When
 * the account is unknown, the first token to name one settles it.
 */
function keepAccount<T extends string | undefined>(
  initialToken: string | undefined,
  getToken: () => Promise<T>,
  account: string | undefined
): { initialToken: string | undefined; getToken: () => Promise<T> } {
  let owner = account?.toLowerCase();
  const isOwn = (token: string) => {
    const holder = tokenAccount(token)?.toLowerCase();
    owner ??= holder;
    return holder === undefined || holder === owner;
  };
  return {
    initialToken:
      initialToken && isOwn(initialToken) ? initialToken : undefined,
    getToken: async () => {
      const token = await getToken();
      if (token && !isOwn(token))
        throw new Error('The browser is signed in to another account');
      return token;
    },
  };
}

/**
 * Sync websocket over any token source: uses the already-fetched token for the
 * initial connect, then calls `getToken` for a fresh token on every reconnect.
 *
 * `documentId` is the sync-service session key — a document id or a collab
 * surface id; the transport is identical. `account` is the one whose edits the
 * connection sends.
 */
export function createTokenRefreshingSocket(
  documentId: string,
  initialToken: string | undefined,
  getToken: GetToken,
  account: string | undefined,
  traceparent?: () => string | undefined
): SyncWebsocket {
  const own = keepAccount(initialToken, getToken, account);
  const connectUrl = (token: string) => {
    const url = `${SYNC_SERVICE_WS_URL}/${documentId}/connect?token=${token}`;
    // Browsers can't set websocket headers, so the trace context rides a
    // query param; the sync service joins its spans to the active
    // transaction's trace.
    const trace = traceparent?.();
    return trace ? `${url}&traceparent=${encodeURIComponent(trace)}` : url;
  };
  let initialUrl = own.initialToken ? connectUrl(own.initialToken) : undefined;
  let fallbackUrl = initialUrl;
  // A cached document has no initial credential. Require fresh authorization
  // for every connection; never turn an offline open into stale-token replay.
  const allowFallback = initialUrl !== undefined;

  const getUrl: UrlResolver = async () => {
    if (initialUrl) {
      const url = initialUrl;
      initialUrl = undefined;
      return url;
    }

    const token = await own.getToken();
    if (!token) {
      if (allowFallback && fallbackUrl) return fallbackUrl;
      throw new Error('Unable to authorize sync connection');
    }

    const refreshedUrl = connectUrl(token);
    fallbackUrl = refreshedUrl;
    return refreshedUrl;
  };

  return createSyncSocket(getUrl);
}

/**
 * Browser sync websocket for a document: uses the already-fetched token for
 * the initial connect, then refetches a fresh permission token on every
 * reconnect.
 */
export function createSyncServiceSocket(
  documentId: string,
  initialToken: string | undefined,
  authorization?: DocumentSyncAuthorization,
  parentSpan?: Span,
  account = cachedUserId()
): SyncWebsocket {
  return createTokenRefreshingSocket(
    documentId,
    authorization ? undefined : initialToken,
    authorization?.getToken ??
      (async () => {
        const response =
          await storageServiceClient.permissionsTokens.createPermissionToken({
            document_id: documentId,
          });
        if (response.isErr()) {
          console.error('failed to fetch permission token', response);
          return undefined;
        }
        return response.value.token;
      }),
    account,
    () => parentSpan?.traceparent()
  );
}

// Callers of one document on a transport share its route, and so its token, so
// each account has a transport of its own.
const routerTransports = new Map<string | undefined, SyncRouterTransport>();
function syncRouterTransport(account: string | undefined): SyncRouterTransport {
  const open = routerTransports.get(account);
  if (open) return open;
  const transport = new SyncRouterTransport(resolveSyncRouterWsUrl);
  routerTransports.set(account, transport);
  return transport;
}

async function refreshPermissionToken(documentId: string): Promise<string> {
  const response =
    await storageServiceClient.permissionsTokens.createPermissionToken({
      document_id: documentId,
    });
  if (response.isErr()) throw new Error('Unable to authorize sync connection');
  return response.value.token;
}

function attachToRouter(
  documentId: string,
  token: string | undefined,
  authorization: DocumentSyncAuthorization | undefined,
  account: string | undefined
): SyncSocket {
  const own = keepAccount(
    authorization ? undefined : token,
    authorization?.getToken ?? (() => refreshPermissionToken(documentId)),
    account
  );
  return syncRouterTransport(account).attach(
    documentId,
    own.initialToken,
    own.getToken
  );
}

/**
 * Live sync source for a document, and the `account` whose edits it sends. A
 * caller that opened its local copy first passes the copy's account; any other
 * opens the copy of the account returned here. A page still loading its user
 * takes the account its token names.
 */
export const createSyncServiceSource = (
  documentId: string,
  token: string | undefined,
  authorization?: DocumentSyncAuthorization,
  parentSpan?: Span,
  account = cachedUserId() ?? (token ? tokenAccount(token) : undefined)
): {
  source: LiveSyncSource;
  doInitialSync: () => ResultAsync<InitialSync, SyncError>;
  account: string | undefined;
} => {
  // Pick a transport for this source's lifetime. Later flag changes apply to
  // newly created sources without interrupting an editor's active sync session.
  const ws: SyncSocket = isFeatureEnabled(syncViaGateway)
    ? attachToRouter(documentId, token, authorization, account)
    : createSyncServiceSocket(
        documentId,
        token,
        authorization,
        parentSpan,
        account
      );
  const state = createWebsocketStateSignal(ws);
  const source = new SyncServiceSource(ws, documentId, {
    status: () => mapToSyncStatus(state()),
  });
  const guarded = authorization
    ? guardDocumentSyncSource(source, source.doInitialSync, authorization)
    : { source, doInitialSync: source.doInitialSync };
  return { ...guarded, account };
};

/**
 * Live sync source for a collab surface. Same transport as documents; only
 * the token endpoint differs (`/collab_surfaces/{id}/token`).
 */
export const createCollabSurfaceSource = (
  surfaceId: string,
  initialToken: string,
  getToken: GetToken,
  account: string | undefined
): {
  source: LiveSyncSource;
  doInitialSync: () => ResultAsync<InitialSync, TimeoutError>;
} => {
  const ws = createTokenRefreshingSocket(
    surfaceId,
    initialToken,
    getToken,
    account
  );
  const state = createWebsocketStateSignal(ws);
  const source = new SyncServiceSource(ws, surfaceId, {
    status: () => mapToSyncStatus(state()),
  });
  return { source, doInitialSync: source.doInitialSync };
};
