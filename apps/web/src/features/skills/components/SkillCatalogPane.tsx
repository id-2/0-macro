import { t } from '@app/lib/i18n';
import type {
  RegisteredSkillSummary,
  SkillScopeKind,
} from '@service-storage/skills';
import {
  Badge,
  Button,
  cn,
  EmptyStatePanel,
  Input,
  Tabs,
  ToggleSwitch,
} from '@ui';
import { For, Show } from 'solid-js';
import {
  SKILLS_FILTER_TABS,
  type SkillsFilterTab,
  type SkillsTabCounts,
  shortSha256,
} from '../core/skills-catalog';

export function scopeLabel(scopeKind: SkillScopeKind): string {
  switch (scopeKind) {
    case 'system':
      return t('skills.scopeSystem');
    case 'personal':
      return t('skills.scopePersonal');
    case 'team':
      return t('skills.scopeTeam');
    case 'extension':
      return t('skills.scopeExtension');
  }
}

const TAB_LABEL_KEYS: Record<SkillsFilterTab, Parameters<typeof t>[0]> = {
  all: 'skills.tabAll',
  enabled: 'skills.tabEnabled',
  starter: 'skills.tabStarter',
  personal: 'skills.tabPersonal',
  team: 'skills.tabTeam',
};

export function SkillCatalogPane(props: {
  items: RegisteredSkillSummary[];
  counts: SkillsTabCounts;
  tab: SkillsFilterTab;
  query: string;
  selectedSkillId: string | undefined;
  loading: boolean;
  error: boolean;
  togglingId: string | undefined;
  onTabChange: (tab: SkillsFilterTab) => void;
  onQueryChange: (query: string) => void;
  onSelectSkill: (skillId: string) => void;
  onToggleSkill: (skillId: string, enabled: boolean) => void;
  onOpenNewSkill: () => void;
  onRetry: () => void;
}) {
  return (
    <div class="flex h-full min-h-0 flex-col bg-surface">
      <header class="flex flex-col gap-3 border-b border-edge-subtle px-4 py-3">
        <div class="flex items-center justify-between gap-2">
          <div>
            <h1 class="text-base font-semibold text-ink">
              {t('skills.title')}
            </h1>
            <p class="text-xs text-ink-muted">{t('skills.subtitle')}</p>
          </div>
          <Button
            size="sm"
            variant="primary"
            onClick={() => props.onOpenNewSkill()}
            data-testid="skills-new-button"
          >
            {t('skills.actionNewSkill')}
          </Button>
        </div>

        <Input
          size="sm"
          value={props.query}
          placeholder={t('skills.searchPlaceholder')}
          onInput={(e) => props.onQueryChange(e.currentTarget.value)}
          data-testid="skills-search-input"
        />

        <Tabs
          aria-label={t('skills.tabsLabel')}
          size="sm"
          wrap
          value={props.tab}
          onChange={(value) => props.onTabChange(value)}
          options={SKILLS_FILTER_TABS.map((value) => ({
            value,
            label: `${t(TAB_LABEL_KEYS[value])} (${props.counts[value]})`,
          }))}
        />
      </header>

      <div class="min-h-0 flex-1 overflow-y-auto p-3">
        <Show
          when={!props.loading}
          fallback={
            <p role="status" class="p-4 text-sm text-ink-muted">
              {t('skills.loading')}
            </p>
          }
        >
          <Show
            when={!props.error}
            fallback={
              <div class="flex flex-col items-start gap-2 p-4">
                <p class="text-sm text-ink">{t('skills.loadError')}</p>
                <Button size="sm" variant="secondary" onClick={props.onRetry}>
                  {t('skills.retry')}
                </Button>
              </div>
            }
          >
            <Show
              when={props.items.length > 0}
              fallback={
                <EmptyStatePanel
                  title={t('skills.emptyTitle')}
                  description={t('skills.emptyDescription')}
                />
              }
            >
              <ul class="flex flex-col gap-2" data-testid="skills-catalog-list">
                <For each={props.items}>
                  {(skill) => {
                    const isSelected = () => props.selectedSkillId === skill.id;
                    return (
                      <li
                        class={cn(
                          'rounded-xl border p-3 transition-colors',
                          isSelected()
                            ? 'border-edge bg-surface-subtle'
                            : 'border-edge-subtle bg-surface hover:border-edge'
                        )}
                        data-testid={`skill-card-${skill.slug}`}
                      >
                        <div class="flex items-start justify-between gap-3">
                          <button
                            type="button"
                            class="min-w-0 flex-1 text-left outline-none"
                            onClick={() => props.onSelectSkill(skill.id)}
                          >
                            <div class="flex flex-wrap items-center gap-1.5">
                              <span class="truncate text-sm font-semibold text-ink">
                                {skill.title}
                              </span>
                              <Badge size="sm" variant="secondary">
                                {scopeLabel(skill.scopeKind)}
                              </Badge>
                              <Badge size="sm" variant="secondary">
                                {t('skills.revisionBadge', {
                                  version: skill.latestRevisionNumber,
                                })}
                              </Badge>
                            </div>
                            <p class="mt-1 line-clamp-2 text-xs text-ink-muted">
                              {skill.description}
                            </p>
                          </button>

                          <div
                            class="shrink-0 pt-0.5"
                            onClick={(e) => e.stopPropagation()}
                          >
                            <ToggleSwitch
                              size="sm"
                              checked={skill.enabled}
                              disabled={props.togglingId === skill.id}
                              label={t('skills.toggleAriaLabel', {
                                title: skill.title,
                              })}
                              labelClass="sr-only"
                              onChange={(nextEnabled: boolean) =>
                                props.onToggleSkill(skill.id, nextEnabled)
                              }
                            />
                          </div>
                        </div>

                        <div class="mt-2.5 flex flex-wrap items-center justify-between gap-2 text-xs text-ink-muted">
                          <div class="flex flex-wrap items-center gap-1">
                            <span class="font-mono text-[11px]">
                              {shortSha256(skill.latestContentSha256, 10)}
                            </span>
                            <For each={skill.tags.slice(0, 3)}>
                              {(tag) => (
                                <span class="rounded bg-surface-subtle px-1.5 py-0.5 text-[11px] text-ink-muted">
                                  #{tag}
                                </span>
                              )}
                            </For>
                          </div>

                          <Show when={skill.activeBindingsCount > 0}>
                            <span>
                              {t('skills.bindingsCount', {
                                count: skill.activeBindingsCount,
                              })}
                            </span>
                          </Show>
                        </div>
                      </li>
                    );
                  }}
                </For>
              </ul>
            </Show>
          </Show>
        </Show>
      </div>
    </div>
  );
}
