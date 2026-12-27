import { formatPanePath } from '@app/lib/split-router/routes/codec';
import {
  createRoutesManifest,
  decodePane,
} from '@app/lib/split-router/routes/manifest';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { err, ok } from 'neverthrow';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { importedArchiveRoute } from '../archive-navigation';
import {
  archiveSearchQuery,
  createArchiveContinuation,
  getLiveArchiveContext,
  listImportedArchives,
} from './imported-archives';
import {
  agentsRouteFromSegments,
  agentsRouteSegments,
  importedArchiveRouteId,
  parseAgentsRoute,
  parseImportedArchiveRoute,
} from './route';

vi.mock('@core/constant/servers', () => ({
  SERVER_HOSTS: { 'agent-harness': 'https://harness.example.com' },
}));
vi.mock('@core/util/fetchWithToken', () => ({ fetchWithToken: vi.fn() }));

const archiveId = '12345678-1234-4234-a234-123456789012';
const liveId = '82345678-1234-4234-a234-123456789012';

beforeEach(() => vi.resetAllMocks());

describe('imported conversations in history and search', () => {
  it('browses archives in archived history, and only searches them from a live history search', () => {
    expect(archiveSearchQuery('live', ' \n ')).toBeUndefined();
    expect(archiveSearchQuery('archived', ' \n ')).toBe('');
    expect(archiveSearchQuery('live', '  a/b & заметка  ')).toBe(
      'a/b & заметка'
    );
    expect(archiveSearchQuery('archived', '  a/b & заметка  ')).toBe(
      'a/b & заметка'
    );
  });

  it('round-trips the stable archived split without treating the archive as a live session', () => {
    const contentId = importedArchiveRouteId(archiveId);
    expect(parseAgentsRoute(contentId)).toBeUndefined();
    expect(parseImportedArchiveRoute(contentId)).toBe(archiveId);
    expect(agentsRouteSegments(contentId)).toEqual([
      'agent-archive',
      archiveId,
    ]);
    expect(agentsRouteFromSegments('agent-archive', archiveId)).toBe(contentId);
    expect(
      agentsRouteFromSegments('agent-archive', `${archiveId}/continue`)
    ).toBeUndefined();
    expect(
      parseImportedArchiveRoute(`agents-session~agents~${liveId}`)
    ).toBeUndefined();

    const manifest = createRoutesManifest({
      definitions: [importedArchiveRoute],
      defaultRoute: () => ({
        matches: [{ id: 'agent-archive', params: { id: archiveId } }],
      }),
    });
    const route = decodePane(manifest, ['agents', 'archive', archiveId]);
    expect(route?.matches).toEqual([
      { id: 'agent-archive', params: { id: archiveId } },
    ]);
    expect(formatPanePath(manifest, route!)).toBe(
      `/agents/archive/${archiveId}`
    );
    expect(
      decodePane(manifest, ['agents', 'archive', 'not-an-id'])
    ).toBeUndefined();
  });

  it('passes search and an opaque cursor through the authenticated harness transport', async () => {
    const page = { items: [], nextCursor: null };
    vi.mocked(fetchWithToken).mockResolvedValueOnce(ok(page));
    const signal = new AbortController().signal;
    await expect(
      listImportedArchives('a/b & заметка', 'opaque/+==', signal)
    ).resolves.toEqual(page);
    const [input, options] = vi.mocked(fetchWithToken).mock.calls[0];
    const url = new URL(String(input));
    expect(`${url.origin}${url.pathname}`).toBe(
      'https://harness.example.com/agent-sessions/archives'
    );
    expect(Object.fromEntries(url.searchParams)).toEqual({
      q: 'a/b & заметка',
      before: 'opaque/+==',
      limit: '20',
    });
    expect(options).toMatchObject({
      method: 'GET',
      personalSession: true,
      signal,
    });
  });

  it('only returns an archive backlink when the owner can still access it', async () => {
    vi.mocked(fetchWithToken)
      .mockResolvedValueOnce(ok({ archiveId }))
      .mockResolvedValueOnce(
        err([{ code: 'NOT_FOUND', message: 'Not found' }])
      );
    const signal = new AbortController().signal;
    await expect(getLiveArchiveContext(liveId, signal)).resolves.toEqual({
      archiveId,
    });
    await expect(getLiveArchiveContext(liveId, signal)).resolves.toBeNull();
    expect(fetchWithToken).toHaveBeenLastCalledWith(
      `https://harness.example.com/agent-sessions/${liveId}/archive-context`,
      { method: 'GET', personalSession: true, signal }
    );
  });

  it('blocks overlapping continues and reuses the same new session ID on retry after an uncertain response', async () => {
    const pending = Promise.withResolvers<never>();
    vi.mocked(fetchWithToken).mockReturnValueOnce(pending.promise);
    const signal = new AbortController().signal;
    const newSessionId = vi.fn(() => liveId);
    const continueConversation = createArchiveContinuation(
      archiveId,
      signal,
      newSessionId
    );
    const first = continueConversation();
    await expect(continueConversation()).resolves.toBeUndefined();
    pending.reject(new Error('connection lost after submission'));
    await expect(first).rejects.toThrow('connection lost');
    vi.mocked(fetchWithToken).mockResolvedValueOnce(
      ok({ archiveId, sessionId: liveId })
    );
    await expect(continueConversation()).resolves.toBe(liveId);
    expect(newSessionId).toHaveBeenCalledTimes(1);
    expect(fetchWithToken).toHaveBeenCalledTimes(2);
    for (const [url, options] of vi.mocked(fetchWithToken).mock.calls) {
      expect(url).toBe(
        `https://harness.example.com/agent-sessions/archives/${archiveId}/continue`
      );
      expect(options).toMatchObject({
        method: 'POST',
        personalSession: true,
        signal,
      });
      expect(JSON.parse(String(options?.body))).toEqual({ sessionId: liveId });
    }
  });
});
