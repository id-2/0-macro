import {
  isRejectedKbScheme,
  KB_URI_PREFIX,
} from '@app/features/kb/core/kb-uri';
import { searchKbRecords } from '@app/features/kb/queries/use-kb';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { debouncedDependent } from '@core/util/debounce';
import { fireAndForget } from '@core/util/fireAndForget';
import type { TimestampedItem } from '@core/util/freshSort';
import { parseKbItemLink } from '@core/util/roxAppUrl';
import type { KbRecordSummary } from '@service-storage/generated/schemas/kbRecordSummary';
import {
  type Accessor,
  createEffect,
  createMemo,
  createSignal,
  onCleanup,
} from 'solid-js';

export type KbRecordCommandItem = {
  id: string;
  kind: 'kb-record';
  bucket: 'kb';
  searchText: string;
  sortTimestamp: number;
  timestamps: TimestampedItem;
  recordId: string;
  name: string;
  fileType: string;
  groupId: string | null;
  groupName: string | null;
  uri: string;
  rank: number;
  snippet: string;
};

export type KbUriCommandItem = {
  id: string;
  kind: 'kb-uri';
  bucket: 'kb';
  searchText: string;
  sortTimestamp: number;
  timestamps: TimestampedItem;
  recordId: string;
  uri: string;
  rejected: boolean;
};

export type KbCommandMenuItem = KbRecordCommandItem | KbUriCommandItem;

export function kbSummaryToCommandItem(
  summary: KbRecordSummary
): KbRecordCommandItem {
  const updatedMs = new Date(summary.updatedAt).getTime() || 0;
  return {
    id: `kb:${summary.id}`,
    kind: 'kb-record',
    bucket: 'kb',
    searchText: [summary.name, summary.groupName ?? '', summary.snippet]
      .filter(Boolean)
      .join(' '),
    sortTimestamp: updatedMs,
    timestamps: {
      viewedAt: undefined,
      updatedAt: summary.updatedAt,
    },
    recordId: summary.id,
    name: summary.name,
    fileType: summary.fileType,
    groupId: summary.groupId ?? null,
    groupName: summary.groupName ?? null,
    uri: summary.uri,
    rank: summary.rank,
    snippet: summary.snippet,
  };
}

/**
 * Inspect pasted or typed KB URI strings inside `Cmd+K`.
 * Canonical `rox://kb/<id>` URIs produce a direct-open item; `x-devonthink*`
 * and `x-rox://` produce a non-navigating rejected item with explicit user feedback.
 */
export function resolveKbQueryIntent(
  rawQuery: string
): KbUriCommandItem | undefined {
  const trimmed = rawQuery.trim();
  if (!trimmed) return undefined;

  if (isRejectedKbScheme(trimmed)) {
    return {
      id: `kb-uri-rejected:${trimmed}`,
      kind: 'kb-uri',
      bucket: 'kb',
      searchText: trimmed,
      sortTimestamp: Date.now(),
      timestamps: { viewedAt: undefined, updatedAt: undefined },
      recordId: '',
      uri: trimmed,
      rejected: true,
    };
  }

  const parsedId = parseKbItemLink(trimmed);
  if (parsedId !== null) {
    const uri = `${KB_URI_PREFIX}${parsedId}`;
    return {
      id: `kb-uri:${parsedId}`,
      kind: 'kb-uri',
      bucket: 'kb',
      searchText: `${uri} ${parsedId}`,
      sortTimestamp: Date.now(),
      timestamps: { viewedAt: undefined, updatedAt: undefined },
      recordId: parsedId,
      uri,
      rejected: false,
    };
  }

  return undefined;
}

export function buildKbOpenPath(item: {
  recordId: string;
  groupId?: string | null;
  revealGroup?: boolean;
}): string {
  const params = new URLSearchParams();
  if (item.revealGroup && item.groupId) {
    params.set('group', item.groupId);
  }
  params.set('record', item.recordId);
  return `/kb?${params.toString()}`;
}

export async function copyKbUriToClipboard(
  uri: string,
  deps: {
    writeText?: (text: string) => Promise<void>;
    onSuccess?: (message: string) => void;
    onFailure?: (message: string) => void;
  } = {}
): Promise<void> {
  const onFailure =
    deps.onFailure ?? ((message: string) => toast.failure(message));
  const onSuccess =
    deps.onSuccess ?? ((message: string) => toast.success(message));
  const recordId = parseKbItemLink(uri);
  if (recordId === null) {
    onFailure(t('commandMenu.kbUnsupportedItemLink'));
    return;
  }
  const writeText =
    deps.writeText ?? ((text: string) => navigator.clipboard.writeText(text));
  try {
    await writeText(`${KB_URI_PREFIX}${recordId}`);
    onSuccess(t('commandMenu.kbCopiedItemLink'));
  } catch {
    onFailure(t('entityActions.toastCopyFailed', { count: 1 }));
  }
}

/**
 * Debounced `/kb/v1/search` hook (`limit: 25`, `sort: 'rank'`) for `Cmd+K`.
 */
export function useKbCommandItems(
  query: Accessor<string>,
  enabled: Accessor<boolean>
): {
  items: Accessor<KbCommandMenuItem[]>;
  isSearching: Accessor<boolean>;
} {
  const [searchHits, setSearchHits] = createSignal<KbRecordCommandItem[]>([]);
  const [isSearching, setIsSearching] = createSignal(false);

  const uriIntent = createMemo(() => resolveKbQueryIntent(query()));
  const rawTrimmed = createMemo(() => query().trim());
  const debouncedTrimmed = debouncedDependent(rawTrimmed, 150);

  // Clear stale hits synchronously on raw query change so nothing from a previous
  // query remains selectable during the debounce window.
  createEffect(() => {
    const active = enabled();
    const trimmed = rawTrimmed();
    const intent = uriIntent();
    setSearchHits([]);
    setIsSearching(active && trimmed.length >= 2 && intent === undefined);
  });

  createEffect(() => {
    const active = enabled();
    const trimmed = debouncedTrimmed();
    const intent = resolveKbQueryIntent(trimmed);

    if (!active || trimmed.length < 2 || intent !== undefined) {
      setSearchHits([]);
      setIsSearching(false);
      return;
    }

    const controller = new AbortController();
    setIsSearching(true);
    const runSearch = async () => {
      try {
        const res = await searchKbRecords(
          {
            query: trimmed,
            limit: 25,
            sort: 'rank',
            sortDirection: 'desc',
          },
          controller.signal
        );
        if (!controller.signal.aborted) {
          setSearchHits(res.items.map(kbSummaryToCommandItem));
        }
      } catch {
        if (!controller.signal.aborted) {
          setSearchHits([]);
        }
      } finally {
        if (!controller.signal.aborted) {
          setIsSearching(false);
        }
      }
    };

    fireAndForget(runSearch(), 'kb');

    onCleanup(() => {
      controller.abort();
    });
  });

  const items = createMemo<KbCommandMenuItem[]>(() => {
    const intent = uriIntent();
    if (intent) return [intent];
    return [...searchHits()].sort((a, b) => b.rank - a.rank);
  });

  return { items, isSearching };
}
