/**
 * The Options panel's choices for one composer, kept beside its unsent text.
 *
 * Each chat keys its own options, the way it keys its draft, so they never
 * follow the person into another chat. Every composer mounted on one key (the
 * Agents page and the phone list's composer) shares one copy, so a send from
 * either clears them for both. Without a key they live only as long as the
 * composer. A key that arrives after the composer mounts (a session whose
 * create is still on the wire) takes over the options already chosen.
 * Explicit logout removes them with the other composer drafts, and a mounted
 * composer stops writing them back.
 */

import { createSharedDrafts } from '@channel/Input/shared-draft';
import { COMPOSER_STORAGE_CLEARED } from '@core/auth/clear-composer-storage';
import { createPersistenceKey } from '@queries/persistence';
import {
  type Accessor,
  createMemo,
  createSignal,
  onCleanup,
  type Signal,
  untrack,
} from 'solid-js';
import { selection } from './core/feedback';
import { isRequestTemplateId } from './core/templates';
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

/** The options key of an agent session's composers. */
export function sessionRequestOptionsKey(sessionId: string | undefined) {
  return sessionId
    ? requestOptionsKey(`agent-session:${sessionId}`)
    : undefined;
}

function isEmpty(options: RequestOptions) {
  return !hasRequestOptions(options) && !options.keep && !options.template;
}

function readOptions(key: string): RequestOptions {
  try {
    const raw = localStorage.getItem(key);
    if (raw == null) return EMPTY_REQUEST_OPTIONS;
    const parsed = JSON.parse(raw) as Partial<RequestOptions> | null;
    if (!parsed || typeof parsed !== 'object') return EMPTY_REQUEST_OPTIONS;
    return {
      ...(typeof parsed.libraryStart === 'number' &&
      Number.isSafeInteger(parsed.libraryStart)
        ? {
            libraryStart: parsed.libraryStart,
            selection: selection(parsed.selection),
          }
        : {}),
      instructions:
        typeof parsed.instructions === 'string' ? parsed.instructions : '',
      format: REQUEST_OUTPUT_FORMATS.includes(
        parsed.format as RequestOptions['format']
      )
        ? (parsed.format as RequestOptions['format'])
        : 'text',
      keep: parsed.keep === true,
      template: isRequestTemplateId(parsed.template) ? parsed.template : null,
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
  let previous: Signal<RequestOptions> = unkeyed;
  let retired = false;
  // The key and the copy it names move together, so a write never lands
  // under one key while showing another's options.
  const held = createMemo(() => {
    const next = key();
    const signal = next
      ? holdOptions(next, () => createSignal(readOptions(next)))
      : unkeyed;
    const chosen = untrack(unkeyed[0]);
    if (
      !retired &&
      previous === unkeyed &&
      signal !== unkeyed &&
      !isEmpty(chosen)
    ) {
      // Options chosen before the key arrived move to it, once.
      signal[1](chosen);
      writeOptions(next, chosen);
      unkeyed[1](EMPTY_REQUEST_OPTIONS);
    }
    previous = signal;
    return { key: next, signal };
  });

  const retire = () => {
    retired = true;
    unkeyed[1](EMPTY_REQUEST_OPTIONS);
    untrack(held).signal[1](EMPTY_REQUEST_OPTIONS);
  };
  window.addEventListener(COMPOSER_STORAGE_CLEARED, retire);
  onCleanup(() => window.removeEventListener(COMPOSER_STORAGE_CLEARED, retire));

  // A composer still open after logout no longer takes changes.
  const setOptions = (next: RequestOptions) => {
    if (retired) return;
    const current = untrack(held);
    current.signal[1](next);
    writeOptions(current.key, next);
  };

  return {
    options: () => held().signal[0](),
    update: (patch: Partial<RequestOptions>) => {
      const current = untrack(() => held().signal[0]());
      const next = { ...current, ...patch };
      if (
        patch.instructions !== undefined &&
        patch.instructions !== current.instructions &&
        patch.libraryStart === undefined
      ) {
        delete next.libraryStart;
        delete next.selection;
      }
      setOptions(next);
    },
    clear: () => setOptions(EMPTY_REQUEST_OPTIONS),
  };
}
