import { SERVER_HOSTS } from '@core/constant/servers';
import { fetchWithToken } from '@core/util/fetchWithToken';
import { fireAndForget } from '@core/util/fireAndForget';
import { type ObjectLike, throwOnErr } from '@core/util/result';
import { statusError } from '@core/util/safeFetch';
import { queryReadyGate } from '@queries/gate';
import type { UseQueryResult } from '@tanstack/solid-query';
import type { Outcome, Read } from '../context/bot-profile-context';

type Host =
  | 'document-storage-service'
  | 'cognition-service'
  | 'agent-harness'
  | 'scheduled-action';

type Refusal = Extract<Outcome, { ok: false }>;

export type Sent<T> = { ok: true; data: T } | Refusal;

export function read<T extends ObjectLike>(
  host: Host,
  path: string,
  signal: AbortSignal
): Promise<T> {
  return throwOnErr(() =>
    fetchWithToken<T>(`${SERVER_HOSTS[host]}${path}`, {
      method: 'GET',
      signal,
    })
  );
}

/** Reads what may not be there: the service answers `null` for nothing. */
export function readNullable<T extends ObjectLike>(
  host: Host,
  path: string,
  signal: AbortSignal
): Promise<T | null> {
  return throwOnErr(() =>
    fetchWithToken<T | null>(`${SERVER_HOSTS[host]}${path}`, {
      method: 'GET',
      signal,
    })
  );
}

/** Sends a change, keeping the status and reason of a refusal: what a person
 *  can do next differs by both. */
export async function send<T extends ObjectLike>(
  host: Host,
  method: 'POST' | 'PUT' | 'PATCH' | 'DELETE',
  path: string,
  body?: object
): Promise<Sent<T>> {
  let refusal: Refusal = { ok: false, status: 0 };
  const result = await fetchWithToken<T>(`${SERVER_HOSTS[host]}${path}`, {
    method,
    body: body && JSON.stringify(body),
    errorResponseHandler: async (response) => {
      refusal = {
        ok: false,
        status: response.status,
        message: await refusalText(response),
      };
      return statusError(response.status);
    },
  });
  return result.isOk() ? { ok: true, data: result.value } : refusal;
}

/** The services put the reason under `message` or `error`. */
async function refusalText(response: Response): Promise<string | undefined> {
  try {
    const body: unknown = await response.json();
    if (typeof body !== 'object' || body === null) return undefined;
    if ('message' in body && typeof body.message === 'string')
      return body.message;
    if ('error' in body && typeof body.error === 'string') return body.error;
  } catch {
    // Not every refusal has a JSON body; its status still says enough.
  }
  return undefined;
}

export function outcomeOf(sent: Sent<unknown>): Outcome {
  return sent.ok ? { ok: true } : sent;
}

export function readOf<T, U>(
  query: UseQueryResult<T>,
  select: (data: T) => U
): Read<U> {
  return {
    status: () => {
      if (queryReadyGate(query)) return 'ready';
      return query.isError ? 'failed' : 'loading';
    },
    data: () => (queryReadyGate(query) ? select(query.data) : undefined),
    retry: () => fireAndForget(query.refetch(), 'bot-profile'),
  };
}

/** Two reads shown as one: ready once both are, failed when either did. */
export function bothReads<A, B, U>(
  first: Read<A>,
  second: Read<B>,
  combine: (first: A, second: B) => U
): Read<U> {
  const reads = [first, second];
  return {
    status: () => {
      if (reads.some((read) => read.status() === 'failed')) return 'failed';
      const ready = reads.every((read) => read.status() === 'ready');
      return ready ? 'ready' : 'loading';
    },
    data: () => {
      const a = first.data();
      const b = second.data();
      return a === undefined || b === undefined ? undefined : combine(a, b);
    },
    retry: () => {
      for (const read of reads) if (read.status() === 'failed') read.retry();
    },
  };
}
