/**
 * Package groups for a host menu of the composer. Each `composerSource` gets
 * its own group; the menu never waits on one. A source that answers late
 * (past {@link COMPOSER_SOURCE_DEADLINE_MS}) or fails shows an error row with
 * a retry, and the host's own groups stay where they are.
 */
import type { ComposerRole, ComposerSourceRow } from '@rox-one/extension-sdk';
import { type Accessor, createEffect, createSignal, on } from 'solid-js';
import { createStore, reconcile } from 'solid-js/store';
import { useOptionalExtensionHost } from '../context/extension-host-context';
import {
  COMPOSER_SOURCE_DEADLINE_MS,
  composerRowMarkdown,
} from '../primitives/composer-sources';
import type { ExtensionHost } from '../primitives/host';
import { settle } from '../primitives/settle';

export { composerRowMarkdown };

export type ComposerSourceGroup = {
  key: string;
  packageId: string;
  title: string;
  status: 'loading' | 'ready' | 'failed';
  rows: readonly ComposerSourceRow[];
};

/** Asks one source; a late or failed answer is `failed`. */
export async function queryComposerGroup(
  host: Pick<ExtensionHost, 'queryComposerSource'>,
  key: string,
  request: { role: ComposerRole; query: string; sessionId?: string },
  deadlineMs = COMPOSER_SOURCE_DEADLINE_MS
): Promise<
  { status: 'ready'; rows: readonly ComposerSourceRow[] } | { status: 'failed' }
> {
  const answer = await settle(
    () => host.queryComposerSource(key, request),
    deadlineMs
  );
  if (!answer.ok || !answer.value.ok) return { status: 'failed' };
  return { status: 'ready', rows: answer.value.rows };
}

/**
 * The package groups of one menu for the current query, in key order after
 * the host's groups. `retry` asks one source again.
 */
export function createComposerSourceGroups(input: {
  role: ComposerRole;
  query: Accessor<string>;
  /** False while the menu is closed: nothing is asked. */
  open: Accessor<boolean>;
  sessionId?: Accessor<string | undefined>;
  host?: ExtensionHost;
}): {
  groups: Accessor<readonly ComposerSourceGroup[]>;
  retry: (key: string) => void;
} {
  const host = input.host ?? useOptionalExtensionHost();
  const [groups, setGroups] = createStore<ComposerSourceGroup[]>([]);
  const [attempt, setAttempt] = createSignal(0);
  // A newer query or retry makes older answers stale.
  const generation = new Map<string, number>();

  const sources = () =>
    host && input.open() ? host.composerSourcesFor(input.role) : [];

  const ask = (key: string, query: string) => {
    if (!host) return;
    const token = (generation.get(key) ?? 0) + 1;
    generation.set(key, token);
    setGroups((group) => group.key === key, 'status', 'loading');
    void queryComposerGroup(host, key, {
      role: input.role,
      query,
      sessionId: input.sessionId?.(),
    }).then((answer) => {
      if (generation.get(key) !== token) return;
      setGroups((group) => group.key === key, {
        status: answer.status,
        rows: answer.status === 'ready' ? answer.rows : [],
      });
    });
  };

  createEffect(
    on([sources, input.query, attempt], ([rows, query]) => {
      if (!host) return;
      setGroups(
        reconcile(
          rows.map((row) => ({
            key: row.key,
            packageId: row.packageId,
            title: host.translate(row.key, row.contribution.titleKey),
            status: 'loading' as const,
            rows: [],
          })),
          { key: 'key' }
        )
      );
      for (const row of rows) ask(row.key, query);
    })
  );

  return {
    groups: () => groups,
    retry: (key) => {
      if (!groups.some((group) => group.key === key)) {
        setAttempt((n) => n + 1);
        return;
      }
      ask(key, input.query());
    },
  };
}
