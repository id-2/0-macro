// SolidJS views for `rox.forage`.

import type { ComponentProps, SlotProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import {
  createMemo,
  createResource,
  createSignal,
  For,
  type JSX,
  Show,
} from 'solid-js';
import {
  buildSnapshotDiff,
  DEFAULT_CRAWLS,
  DEFAULT_SNAPSHOTS,
  isSafeHttpsUrl,
  loadSnapshots,
} from './model';

export function ForagePanel(props: ComponentProps): JSX.Element {
  const { Badge, Card, DiffView, EmptyStatePanel, Panel, ProgressPill, Tabs } =
    getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [tab, setTab] = createSignal<'snapshots' | 'crawls' | 'diff'>(
    'snapshots'
  );
  const [diffStyle, setDiffStyle] = createSignal<'split' | 'unified'>(
    'unified'
  );

  const [loadedSnapshots] = createResource(() => loadSnapshots(props.host));
  const snapshots = createMemo(() => loadedSnapshots() ?? DEFAULT_SNAPSHOTS);
  const diffData = createMemo(() => {
    const list = snapshots();
    if (list.length < 2) return null;
    const before = list[0];
    const after = list[1];
    if (!before || !after) return null;
    return buildSnapshotDiff(before, after);
  });

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="forage-panel"
      aria-label={t('aria_forage_panel')}
    >
      <Panel.Header class="flex items-center justify-between gap-2">
        <span class="font-semibold text-ink">{t('panel_forage')}</span>
        <Badge size="xs" variant="secondary">
          {snapshots().length}
        </Badge>
      </Panel.Header>

      <Panel.Toolbar>
        <Tabs
          size="sm"
          value={tab()}
          aria-label={t('aria_forage_panel')}
          onChange={(next: 'snapshots' | 'crawls' | 'diff') => setTab(next)}
          options={[
            {
              value: 'snapshots',
              label: t('tab_snapshots'),
              count: snapshots().length,
            },
            {
              value: 'crawls',
              label: t('tab_crawls'),
              count: DEFAULT_CRAWLS.length,
            },
            { value: 'diff', label: t('tab_diff') },
          ]}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-2 p-3">
        <Show when={tab() === 'snapshots'}>
          <Show
            when={snapshots().length > 0}
            fallback={
              <EmptyStatePanel centered description={t('empty_snapshots')} />
            }
          >
            <For each={snapshots()}>
              {(snap) => (
                <Card variant="outlined" data-testid={`forage-snap-${snap.id}`}>
                  <Card.Body class="flex flex-col gap-1.5 p-3 text-xs">
                    <div class="flex flex-wrap items-center justify-between gap-2">
                      <span class="font-medium text-ink">{snap.title}</span>
                      <Badge size="xs" variant="outline">
                        {t('label_hash')}: {snap.contentHash}
                      </Badge>
                    </div>
                    <span class="truncate font-mono text-ink-muted">
                      {snap.url}
                    </span>
                    <span class="text-ink-subtle tabular-nums">
                      {snap.capturedAt}
                    </span>
                  </Card.Body>
                </Card>
              )}
            </For>
          </Show>
        </Show>

        <Show when={tab() === 'crawls'}>
          <For each={DEFAULT_CRAWLS}>
            {(job) => (
              <Card variant="outlined" data-testid={`forage-crawl-${job.id}`}>
                <Card.Body class="flex items-center justify-between gap-2 p-3 text-xs">
                  <div class="flex flex-col gap-0.5">
                    <span class="font-mono font-medium text-ink">
                      {job.scope}
                    </span>
                    <span class="text-ink-muted">
                      {t(`crawl_${job.status}`)}
                    </span>
                  </div>
                  <ProgressPill
                    value={job.pagesDone}
                    max={job.maxPages}
                    label={t('label_pages', {
                      done: job.pagesDone,
                      max: job.maxPages,
                    })}
                  />
                </Card.Body>
              </Card>
            )}
          </For>
        </Show>

        <Show when={tab() === 'diff'}>
          <Show
            when={diffData()}
            fallback={
              <EmptyStatePanel centered description={t('empty_snapshots')} />
            }
          >
            {(diff) => (
              <div data-testid="forage-diff-view">
                <DiffView.Root
                  patch={diff().patch}
                  diffStyle={diffStyle()}
                  files={[
                    {
                      path: diff().path,
                      kind: 'modified',
                      additions: diff().additions,
                      deletions: diff().deletions,
                      binary: false,
                      patchOmitted: false,
                    },
                  ]}
                >
                  <div class="mb-2 flex justify-end">
                    <DiffView.StyleToggle
                      value={diffStyle()}
                      onChange={setDiffStyle}
                    />
                  </div>
                  <DiffView.Stack />
                </DiffView.Root>
              </div>
            )}
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}

export function ForageCiteDirectiveSlot(
  props: SlotProps<'message-directive'>
): JSX.Element {
  const { Badge, Button, Card } = getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const snapshot = () => props.props.attrs.snapshot ?? 'unknown';
  const lines = () => props.props.attrs.lines ?? '1';
  const rawUrl = () => props.props.attrs.url ?? '';
  const safeUrl = () => (rawUrl() && isSafeHttpsUrl(rawUrl()) ? rawUrl() : '');
  const blocked = () => Boolean(rawUrl() && !safeUrl());

  return (
    <Card
      variant="outlined"
      class="border-accent/35 bg-accent-bg p-2.5"
      data-testid="forage-cite-directive"
      aria-label={t('aria_cite_directive')}
    >
      <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
        <div class="flex items-center gap-2">
          <span class="font-semibold text-accent">{t('cite_label')}</span>
          <Badge size="xs" variant="secondary">
            {snapshot()}
          </Badge>
          <span class="font-mono text-ink-muted">
            {t('cite_lines', { lines: lines() })}
          </span>
        </div>
        <Show when={safeUrl()}>
          {(url) => (
            <Button
              size="xs"
              variant="outline"
              onClick={() => {
                if (isSafeHttpsUrl(url()) && typeof window !== 'undefined') {
                  window.open(url(), '_blank', 'noopener,noreferrer');
                }
              }}
            >
              {t('cite_open')}
            </Button>
          )}
        </Show>
        <Show when={blocked()}>
          <Badge
            size="xs"
            variant="outline"
            class="border-failure/35 bg-failure-bg text-failure-ink"
            data-testid="forage-cite-blocked"
          >
            {t('cite_blocked_url')}
          </Badge>
        </Show>
      </div>
    </Card>
  );
}
