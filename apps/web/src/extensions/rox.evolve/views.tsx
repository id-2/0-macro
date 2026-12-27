// SolidJS views for `rox.evolve`.

import type { ComponentProps } from '@rox-one/extension-sdk';
import { getExtensionUiKit, useHostTranslate } from '@rox-one/extension-sdk/ui';
import { createResource, createSignal, For, type JSX, Show } from 'solid-js';
import {
  applyCandidateDecision,
  type CandidateStatus,
  DEFAULT_EVOLVE_STATE,
  type EvolveState,
  loadEvolveState,
  saveEvolveState,
} from './model';

function candidateVariant(
  status: CandidateStatus
): 'success' | 'outline' | 'secondary' {
  switch (status) {
    case 'approved':
      return 'success';
    case 'rejected':
    case 'deferred':
      return 'outline';
    default:
      return 'secondary';
  }
}

export function EvolvePanel(props: ComponentProps): JSX.Element {
  const { Badge, Button, Card, EmptyStatePanel, Panel, Tabs, toast } =
    getExtensionUiKit();
  const t = useHostTranslate(props.host);

  const [tab, setTab] = createSignal<'wiki' | 'candidates'>('wiki');
  const [state, setState] = createSignal<EvolveState>(DEFAULT_EVOLVE_STATE);

  let mutated = false;
  createResource(async () => {
    const loaded = await loadEvolveState(props.host);
    if (!mutated) setState(loaded);
    return loaded;
  });

  const decide = async (
    candidateId: string,
    decision: Exclude<CandidateStatus, 'pending'>
  ) => {
    mutated = true;
    const next = applyCandidateDecision(state(), candidateId, decision);
    setState(next);
    await saveEvolveState(props.host, next);
    toast.success(
      t('toast_candidate_updated', { status: t(`status_${decision}`) })
    );
  };

  return (
    <Panel
      class="h-full min-h-0 text-sm text-ink"
      data-testid="evolve-panel"
      aria-label={t('aria_evolve_panel')}
    >
      <Panel.Header class="flex items-center justify-between gap-2">
        <span class="font-semibold text-ink">{t('panel_evolve')}</span>
        <Badge size="xs" variant="secondary">
          {state().entries.length}
        </Badge>
      </Panel.Header>

      <Panel.Toolbar>
        <Tabs
          size="sm"
          value={tab()}
          aria-label={t('aria_evolve_panel')}
          onChange={(next: 'wiki' | 'candidates') => setTab(next)}
          options={[
            {
              value: 'wiki',
              label: t('tab_wiki'),
              count: state().entries.length,
            },
            {
              value: 'candidates',
              label: t('tab_candidates'),
              count: state().candidates.filter((c) => c.status === 'pending')
                .length,
            },
          ]}
        />
      </Panel.Toolbar>

      <Panel.Body scroll class="flex flex-col gap-2 p-3">
        <Show
          when={tab() === 'wiki'}
          fallback={
            <div
              class="flex flex-col gap-2"
              data-testid="evolve-candidates-list"
            >
              <Show
                when={state().candidates.length > 0}
                fallback={
                  <EmptyStatePanel
                    centered
                    description={t('empty_candidates')}
                  />
                }
              >
                <For each={state().candidates}>
                  {(cand) => (
                    <Card
                      variant="outlined"
                      data-testid={`evolve-candidate-${cand.id}`}
                    >
                      <Card.Body class="flex flex-col gap-1.5 p-3 text-xs">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                          <div class="flex items-center gap-1.5">
                            <Badge size="xs" variant="accent">
                              {t(`kind_${cand.kind}`)}
                            </Badge>
                            <Badge
                              size="xs"
                              variant={candidateVariant(cand.status)}
                              class={
                                cand.status === 'rejected'
                                  ? 'border-failure/35 bg-failure-bg text-failure-ink'
                                  : cand.status === 'deferred'
                                    ? 'border-warning/35 bg-warning-bg text-warning-ink'
                                    : undefined
                              }
                            >
                              {t(`status_${cand.status}`)}
                            </Badge>
                          </div>
                          <Badge size="xs" variant="outline">
                            {t('label_provenance')}: {cand.provenance}
                          </Badge>
                        </div>
                        <span class="font-medium text-ink">{cand.title}</span>
                        <p class="text-ink-muted">{cand.summary}</p>
                        <div class="flex items-center gap-1.5 pt-1">
                          <Button
                            size="xs"
                            variant="primary"
                            data-testid={`evolve-approve-${cand.id}`}
                            onClick={() => {
                              void decide(cand.id, 'approved');
                            }}
                          >
                            {t('action_approve')}
                          </Button>
                          <Button
                            size="xs"
                            variant="secondary"
                            data-testid={`evolve-defer-${cand.id}`}
                            onClick={() => {
                              void decide(cand.id, 'deferred');
                            }}
                          >
                            {t('action_defer')}
                          </Button>
                          <Button
                            size="xs"
                            variant="ghost"
                            data-testid={`evolve-reject-${cand.id}`}
                            onClick={() => {
                              void decide(cand.id, 'rejected');
                            }}
                          >
                            {t('action_reject')}
                          </Button>
                        </div>
                      </Card.Body>
                    </Card>
                  )}
                </For>
              </Show>
            </div>
          }
        >
          <Show
            when={state().entries.length > 0}
            fallback={
              <EmptyStatePanel centered description={t('empty_entries')} />
            }
          >
            <div class="flex flex-col gap-2" data-testid="evolve-wiki-list">
              <For each={state().entries}>
                {(entry) => (
                  <Card variant="outlined">
                    <Card.Body class="flex flex-col gap-1.5 p-3 text-xs">
                      <div class="flex flex-wrap items-center justify-between gap-2">
                        <Badge size="xs" variant="secondary">
                          {t(`kind_${entry.kind}`)}
                        </Badge>
                        <Badge size="xs" variant="outline">
                          {t('label_provenance')}: {entry.provenance}
                        </Badge>
                      </div>
                      <span class="font-medium text-ink">{entry.title}</span>
                      <p class="text-ink-muted">{entry.summary}</p>
                    </Card.Body>
                  </Card>
                )}
              </For>
            </div>
          </Show>
        </Show>
      </Panel.Body>
    </Panel>
  );
}
