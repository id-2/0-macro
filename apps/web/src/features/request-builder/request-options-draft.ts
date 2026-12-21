/**
 * The Options panel's choices for one composer, kept beside its unsent text.
 *
 * Each chat keys its own options, the way it keys its draft, so they never
 * follow the person into another chat. Every composer mounted on one key (the
 * Agents page and the phone list's composer) shares one copy, so a send from
 * either clears them for both. Without a key they live only as long as the
 * composer. A key that arrives after the composer mounts (a session whose
 * create is still on the wire) takes over the options already chosen.
 * Explicit logout removes them with the other composer drafts.
 */

import { createSharedDrafts } from '@channel/Input/shared-draft';
import { createPersistenceKey } from '@queries/persistence';
import {
  type Accessor,
  createMemo,
  createSignal,
  type Signal,
  untrack,
} from 'solid-js';
import {
  EMPTY_REQUEST_OPTIONS,
  hasRequestOptions,
  REQUEST_OUTPUT_FORMATS,
  type RequestOptions,
} from './request-options';

/**
 * The storage key for the options of one chat's composer. Logout clears every
 * key under `request-options:` (`clearComposerStorage`).
 */
export function requestOptionsKey(scope: string) {
  return createPersistenceKey(`request-options:${scope}`, 0);
}

function isEmpty(options: RequestOptions) {
  return !hasRequestOptions(options) && !options.keep;
}

function readOptions(key: string): RequestOptions {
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

const holdOptions = createSharedDrafts<Signal<RequestOptions>>();

export function createRequestOptionsDraft(key: Accessor<string | undefined>) {
  const unkeyed = createSignal(EMPTY_REQUEST_OPTIONS);
  let shown: Signal<RequestOptions> = unkeyed;
  const held = createMemo(() => {
    const next = key();
    const previous = shown;
    shown = next
      ? holdOptions(next, () => createSignal(readOptions(next)))
      : unkeyed;
    const chosen = untrack(previous[0]);
    if (previous === unkeyed && shown !== unkeyed && !isEmpty(chosen)) {
      shown[1](chosen);
      writeOptions(next, chosen);
    }
    return shown;
  });

  const setOptions = (next: RequestOptions) => {
    untrack(held)[1](next);
    writeOptions(untrack(key), next);
  };

  return {
    options: () => held()[0](),
    setOptions,
    update: (patch: Partial<RequestOptions>) =>
      setOptions({ ...untrack(() => held()[0]()), ...patch }),
    clear: () => setOptions(EMPTY_REQUEST_OPTIONS),
  };
}
