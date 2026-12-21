/**
 * The Options panel's choices for one composer, kept beside its unsent text.
 *
 * Each chat keys its own options, the way it keys its draft, so they never
 * follow the person into another chat. Without a key they live only as long
 * as the composer. A key that arrives after the composer mounts (a session
 * whose create is still on the wire) takes over the options already chosen.
 */

import { createPersistenceKey } from '@queries/persistence';
import {
  type Accessor,
  createEffect,
  createSignal,
  on,
  untrack,
} from 'solid-js';
import {
  EMPTY_REQUEST_OPTIONS,
  hasRequestOptions,
  REQUEST_OUTPUT_FORMATS,
  type RequestOptions,
} from './request-options';

/** The storage key for the options of one chat's composer. */
export function requestOptionsKey(scope: string) {
  return createPersistenceKey(`request-options:${scope}`, 0);
}

function isEmpty(options: RequestOptions) {
  return !hasRequestOptions(options) && !options.keep;
}

function readOptions(key: string | undefined): RequestOptions {
  if (!key) return EMPTY_REQUEST_OPTIONS;
  try {
    const raw = localStorage.getItem(key);
    if (raw == null) return EMPTY_REQUEST_OPTIONS;
    const parsed = JSON.parse(raw) as Partial<RequestOptions> | null;
    if (!parsed || typeof parsed !== 'object') return EMPTY_REQUEST_OPTIONS;
    return {
      instructions:
        typeof parsed.instructions === 'string' ? parsed.instructions : '',
      format: REQUEST_OUTPUT_FORMATS.includes(
        parsed.format as RequestOptions['format']
      )
        ? (parsed.format as RequestOptions['format'])
        : 'text',
      keep: parsed.keep === true,
    };
  } catch {
    return EMPTY_REQUEST_OPTIONS;
  }
}

function writeOptions(key: string | undefined, options: RequestOptions) {
  if (!key) return;
  try {
    if (isEmpty(options)) localStorage.removeItem(key);
    else localStorage.setItem(key, JSON.stringify(options));
  } catch {
    // A full or blocked store leaves the in-memory options usable.
  }
}

export function createRequestOptionsDraft(key: Accessor<string | undefined>) {
  let currentKey = untrack(key);
  const [options, setOptionsSignal] = createSignal(readOptions(currentKey));

  const setOptions = (next: RequestOptions) => {
    setOptionsSignal(next);
    writeOptions(currentKey, next);
  };

  createEffect(
    on(
      key,
      (next) => {
        if (next === currentKey) return;
        const previous = currentKey;
        currentKey = next;
        const chosen = untrack(options);
        if (!previous && next && !isEmpty(chosen)) {
          writeOptions(next, chosen);
          return;
        }
        setOptionsSignal(readOptions(next));
      },
      { defer: true }
    )
  );

  return {
    options,
    setOptions,
    update: (patch: Partial<RequestOptions>) =>
      setOptions({ ...untrack(options), ...patch }),
    clear: () => setOptions(EMPTY_REQUEST_OPTIONS),
  };
}
