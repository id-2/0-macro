import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { ThrownResultError, throwOnErr } from '@core/util/result';

export type ImportedArchive = {
  id: string;
  source: string;
  title: string;
  createdAt: string;
  updatedAt: string;
  archivedAt: string;
};

export type ImportedArchiveMessage = {
  role: 'user' | 'assistant' | 'system' | 'tool';
  content: string;
  createdAt: string | null;
};

type ArchiveDetail = ImportedArchive & { messages: ImportedArchiveMessage[] };
type ArchivePage = { items: ImportedArchive[]; nextCursor: string | null };
type ArchiveContext = { archiveId: string };

const sessionsUrl = () => `${SERVER_HOSTS['agent-harness']}/agent-sessions`;
const archiveUrl = (archiveId: string) =>
  `${sessionsUrl()}/archives/${encodeURIComponent(archiveId)}`;

/** Imported history is its own list, not a live session filter or result type. */
export function archiveSearchQuery(view: 'live' | 'archived', input: string) {
  const query = input.trim();
  return view === 'archived' || query ? query : undefined;
}

export function listImportedArchives(
  q: string,
  before: string | undefined,
  signal: AbortSignal
) {
  const params = new URLSearchParams({ limit: '20' });
  if (q) params.set('q', q);
  if (before) params.set('before', before);
  return throwOnErr(() =>
    fetchWithToken<ArchivePage>(`${sessionsUrl()}/archives?${params}`, {
      method: 'GET',
      personalSession: true,
      signal,
    })
  );
}

export function getImportedArchive(archiveId: string, signal: AbortSignal) {
  return throwOnErr(() =>
    fetchWithToken<ArchiveDetail>(archiveUrl(archiveId), {
      method: 'GET',
      personalSession: true,
      signal,
    })
  );
}

export async function getLiveArchiveContext(
  sessionId: string,
  signal: AbortSignal
) {
  const response = await fetchWithToken<ArchiveContext>(
    `${sessionsUrl()}/${encodeURIComponent(sessionId)}/archive-context`,
    { method: 'GET', personalSession: true, signal }
  );
  if (response.isErr()) {
    if (response.error.some(({ code }) => code === 'NOT_FOUND')) return null;
    throw new ThrownResultError(response.error);
  }
  return response.value;
}

/** Hold the same request ID when a lost response leaves the outcome unknown. */
export function createArchiveContinuation(
  archiveId: string,
  signal: AbortSignal,
  newSessionId: () => string = () => crypto.randomUUID()
) {
  let sessionId: string | undefined;
  let pending = false;
  let continued = false;
  return async () => {
    if (pending || continued || signal.aborted) return;
    sessionId ??= newSessionId();
    pending = true;
    try {
      const response = await throwOnErr(() =>
        fetchWithToken<ArchiveContext & { sessionId: string }>(
          `${archiveUrl(archiveId)}/continue`,
          {
            method: 'POST',
            personalSession: true,
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ sessionId }),
            signal,
          }
        )
      );
      continued = true;
      return response.sessionId;
    } finally {
      pending = false;
    }
  };
}
