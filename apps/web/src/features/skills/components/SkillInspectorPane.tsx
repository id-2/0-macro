import { formatLocale, t } from '@app/lib/i18n';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import type {
  RegisteredSkillDetail,
  SkillBindingTargetKind,
} from '@service-storage/skills';
import {
  Badge,
  Button,
  CopyButton,
  EmptyStatePanel,
  Input,
  ToggleSwitch,
} from '@ui';
import { createSignal, For, Show } from 'solid-js';
import { isReadOnlySkillScope, shortSha256 } from '../core/skills-catalog';
import { scopeLabel } from './SkillCatalogPane';
import { SkillMarkdownPreview } from './SkillMarkdownPreview';

function targetKindLabel(kind: SkillBindingTargetKind): string {
  switch (kind) {
    case 'agent':
      return t('skills.targetAgent');
    case 'routine':
      return t('skills.targetRoutine');
    case 'teammate':
      return t('skills.targetTeammate');
  }
}

export function SkillInspectorPane(props: {
  detail: RegisteredSkillDetail | undefined;
  loading: boolean;
  toggling: boolean;
  bindingBusy: boolean;
  onBackMobile: () => void;
  onToggle: (skillId: string, enabled: boolean) => void;
  onFork: (detail: RegisteredSkillDetail) => void;
  onEditRevision: (detail: RegisteredSkillDetail) => void;
  onArchive: (skillId: string) => void;
  onAddBinding: (params: {
    skillId: string;
    targetKind: SkillBindingTargetKind;
    targetId: string;
    pinnedRevisionId?: string;
  }) => Promise<void>;
  onRemoveBinding: (skillId: string, bindingId: string) => void;
}) {
  const [targetKind, setTargetKind] =
    createSignal<SkillBindingTargetKind>('agent');
  const [targetId, setTargetId] = createSignal('');
  const [pinnedRevisionId, setPinnedRevisionId] = createSignal('');

  const handleAddBinding = async (e: SubmitEvent, skillId: string) => {
    e.preventDefault();
    const cleanTarget = targetId().trim();
    if (!cleanTarget || props.bindingBusy) return;
    await props.onAddBinding({
      skillId,
      targetKind: targetKind(),
      targetId: cleanTarget,
      pinnedRevisionId: pinnedRevisionId() || undefined,
    });
    setTargetId('');
    setPinnedRevisionId('');
  };

  return (
    <div class="flex h-full min-h-0 flex-col bg-surface">
      <Show
        when={props.detail}
        fallback={
          <div class="flex h-full items-center justify-center p-6">
            <Show
              when={!props.loading}
              fallback={
                <p role="status" class="text-sm text-ink-muted">
                  {t('skills.loading')}
                </p>
              }
            >
              <EmptyStatePanel
                title={t('skills.inspectorEmptyTitle')}
                description={t('skills.inspectorEmptyDescription')}
              />
            </Show>
          </div>
        }
      >
        {(detail) => (
          <>
            <header class="flex flex-col gap-3 border-b border-edge-subtle px-5 py-4">
              <div class="flex items-center justify-between gap-2 lg:hidden">
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => props.onBackMobile()}
                >
                  <ArrowLeftIcon class="size-4" />
                  <span>{t('skills.backToCatalog')}</span>
                </Button>
              </div>

              <div class="flex flex-wrap items-start justify-between gap-3">
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <h2 class="text-lg font-semibold text-ink">
                      {detail().title}
                    </h2>
                    <Badge size="sm" variant="secondary">
                      {scopeLabel(detail().scopeKind)}
                    </Badge>
                    <Badge size="sm" variant="secondary">
                      {t('skills.revisionBadge', {
                        version: detail().latestRevisionNumber,
                      })}
                    </Badge>
                    <Show when={detail().forkedFromSkillId}>
                      <Badge size="sm" variant="secondary">
                        {t('skills.forkedFromBadge')}
                      </Badge>
                    </Show>
                  </div>
                  <p class="mt-1 font-mono text-xs text-ink-muted">
                    {detail().slug}
                  </p>
                  <Show when={detail().description}>
                    <p class="mt-1.5 text-sm text-ink-muted">
                      {detail().description}
                    </p>
                  </Show>
                </div>

                <div class="flex flex-wrap items-center gap-2">
                  <ToggleSwitch
                    size="md"
                    checked={detail().enabled}
                    disabled={props.toggling}
                    label={t('skills.statusEnabled')}
                    labelClass="text-xs font-medium text-ink"
                    onChange={(enabled: boolean) =>
                      props.onToggle(detail().id, enabled)
                    }
                  />

                  <Show
                    when={!isReadOnlySkillScope(detail().scopeKind)}
                    fallback={
                      <Button
                        size="sm"
                        variant="secondary"
                        onClick={() => props.onFork(detail())}
                        data-testid="skill-fork-starter-button"
                      >
                        {t('skills.actionForkStarter')}
                      </Button>
                    }
                  >
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => props.onEditRevision(detail())}
                      data-testid="skill-publish-revision-button"
                    >
                      {t('skills.actionNewRevision')}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => props.onFork(detail())}
                    >
                      {t('skills.actionForkSkill')}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => props.onArchive(detail().id)}
                    >
                      {t('skills.actionArchive')}
                    </Button>
                  </Show>
                </div>
              </div>
            </header>

            <div class="min-h-0 flex-1 space-y-6 overflow-y-auto px-5 py-4">
              <section aria-labelledby="skill-instructions-heading">
                <div class="mb-2 flex items-center justify-between">
                  <h3
                    id="skill-instructions-heading"
                    class="text-xs font-semibold uppercase tracking-wide text-ink-muted"
                  >
                    {t('skills.sectionInstructions')}
                  </h3>
                  <div class="flex items-center gap-1.5 font-mono text-xs text-ink-muted">
                    <span>
                      sha256:{shortSha256(detail().latestContentSha256, 12)}
                    </span>
                    <CopyButton
                      value={detail().latestContentSha256}
                      aria-label={t('skills.copyDigestLabel')}
                    />
                  </div>
                </div>
                <div class="rounded-xl border border-edge-subtle bg-surface p-4">
                  <SkillMarkdownPreview
                    markdownBody={detail().latestMarkdownBody}
                  />
                </div>
              </section>

              <section aria-labelledby="skill-bindings-heading">
                <h3
                  id="skill-bindings-heading"
                  class="mb-2 text-xs font-semibold uppercase tracking-wide text-ink-muted"
                >
                  {t('skills.sectionBindings')}
                </h3>

                <div class="space-y-3 rounded-xl border border-edge-subtle bg-surface p-4">
                  <Show
                    when={detail().bindings.length > 0}
                    fallback={
                      <p class="text-xs text-ink-muted">
                        {t('skills.bindingsEmpty')}
                      </p>
                    }
                  >
                    <ul class="divide-y divide-edge-subtle">
                      <For each={detail().bindings}>
                        {(binding) => (
                          <li class="flex flex-wrap items-center justify-between gap-2 py-2 first:pt-0 last:pb-0">
                            <div class="flex flex-wrap items-center gap-2 text-xs">
                              <Badge size="sm" variant="secondary">
                                {targetKindLabel(binding.targetKind)}
                              </Badge>
                              <span class="font-medium text-ink">
                                {binding.targetId}
                              </span>
                              <Badge size="sm" variant="secondary">
                                {t('skills.revisionBadge', {
                                  version: binding.pinnedRevisionNumber,
                                })}
                              </Badge>
                              <span class="font-mono text-[11px] text-ink-muted">
                                sha256:{shortSha256(binding.pinnedSha256, 12)}
                              </span>
                            </div>

                            <Button
                              size="sm"
                              variant="ghost"
                              disabled={props.bindingBusy}
                              onClick={() =>
                                props.onRemoveBinding(detail().id, binding.id)
                              }
                            >
                              {t('skills.bindingRemoveButton')}
                            </Button>
                          </li>
                        )}
                      </For>
                    </ul>
                  </Show>

                  <form
                    class="grid grid-cols-1 gap-2 border-t border-edge-subtle pt-3 sm:grid-cols-[120px_1fr_140px_auto]"
                    onSubmit={(e) => void handleAddBinding(e, detail().id)}
                  >
                    <select
                      aria-label={t('skills.bindingTargetKindLabel')}
                      class="h-8 rounded-lg border border-edge bg-surface px-2 text-xs text-ink"
                      value={targetKind()}
                      onChange={(e) =>
                        setTargetKind(
                          e.currentTarget.value as SkillBindingTargetKind
                        )
                      }
                    >
                      <option value="agent">{t('skills.targetAgent')}</option>
                      <option value="routine">
                        {t('skills.targetRoutine')}
                      </option>
                      <option value="teammate">
                        {t('skills.targetTeammate')}
                      </option>
                    </select>

                    <Input
                      size="sm"
                      aria-label={t('skills.bindingTargetIdLabel')}
                      value={targetId()}
                      placeholder={t('skills.bindingTargetIdPlaceholder')}
                      onInput={(e) => setTargetId(e.currentTarget.value)}
                    />

                    <select
                      aria-label={t('skills.bindingRevisionLabel')}
                      class="h-8 rounded-lg border border-edge bg-surface px-2 text-xs text-ink"
                      value={pinnedRevisionId()}
                      onChange={(e) =>
                        setPinnedRevisionId(e.currentTarget.value)
                      }
                    >
                      <option value="">
                        {t('skills.bindingRevisionLatest', {
                          version: detail().latestRevisionNumber,
                        })}
                      </option>
                      <For each={detail().revisions}>
                        {(rev) => (
                          <option value={rev.id}>
                            {t('skills.revisionBadge', {
                              version: rev.revisionNumber,
                            })}{' '}
                            ({shortSha256(rev.contentSha256, 8)})
                          </option>
                        )}
                      </For>
                    </select>

                    <Button
                      type="submit"
                      size="sm"
                      variant="secondary"
                      disabled={props.bindingBusy || !targetId().trim()}
                    >
                      {t('skills.bindingAddButton')}
                    </Button>
                  </form>
                </div>
              </section>

              <section aria-labelledby="skill-revisions-heading">
                <h3
                  id="skill-revisions-heading"
                  class="mb-2 text-xs font-semibold uppercase tracking-wide text-ink-muted"
                >
                  {t('skills.sectionRevisions')}
                </h3>
                <ul class="divide-y divide-edge-subtle rounded-xl border border-edge-subtle bg-surface px-4 py-2">
                  <For each={detail().revisions}>
                    {(revision) => (
                      <li class="flex flex-wrap items-center justify-between gap-2 py-2.5 text-xs">
                        <div class="flex flex-wrap items-center gap-2">
                          <Badge size="sm" variant="secondary">
                            {t('skills.revisionBadge', {
                              version: revision.revisionNumber,
                            })}
                          </Badge>
                          <span class="text-ink">
                            {t('skills.revisionMeta', {
                              author: revision.createdBy,
                            })}
                          </span>
                          <span class="text-ink-muted">
                            {new Intl.DateTimeFormat(formatLocale(), {
                              dateStyle: 'medium',
                              timeStyle: 'short',
                            }).format(new Date(revision.createdAt))}
                          </span>
                        </div>

                        <div class="flex items-center gap-1.5 font-mono text-[11px] text-ink-muted">
                          <span>
                            sha256:{shortSha256(revision.contentSha256, 12)}
                          </span>
                          <CopyButton
                            value={revision.contentSha256}
                            aria-label={t('skills.copyDigestLabel')}
                          />
                        </div>
                      </li>
                    )}
                  </For>
                </ul>
              </section>
            </div>
          </>
        )}
      </Show>
    </div>
  );
}
