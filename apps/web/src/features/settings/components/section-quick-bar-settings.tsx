import {
  getAllTilesForSection,
  SECTION_QUICK_META,
  SECTION_QUICK_ORDER,
} from '@app/components/app/section-quick-bar/section-quick-registry';
import type { SectionQuickId } from '@app/components/app/section-quick-bar/types';
import { useSectionQuickPrefs } from '@app/components/app/section-quick-bar/use-section-quick-prefs';
import { t } from '@app/lib/i18n';
import ArrowCounterClockwiseIcon from '@icon/system/regular/arrow-counter-clockwise.svg';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import CaretUpIcon from '@icon/system/regular/caret-up.svg';
import { createSignal, For, Show } from 'solid-js';

export function SectionQuickBarSettings() {
  const prefs = useSectionQuickPrefs();
  const [expanded, setExpanded] = createSignal<SectionQuickId | null>(
    SECTION_QUICK_ORDER[0] ?? null
  );

  const toggleExpand = (sectionId: SectionQuickId) => {
    setExpanded((prev) => (prev === sectionId ? null : sectionId));
  };

  return (
    <div class="flex flex-col gap-3" data-section-quick-bar-settings>
      <div class="flex items-start justify-between gap-3">
        <div>
          <h3 class="text-sm font-medium text-ink">
            {t('settingsNavigation.quickActions')}
          </h3>
          <p class="mt-0.5 text-xs text-ink-muted">
            {t('settingsNavigation.quickActionsDescription')}
          </p>
        </div>
        <button
          type="button"
          onClick={() => prefs.resetAll()}
          class="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-edge-muted bg-panel px-2.5 py-1.5 text-xs font-medium text-ink-muted transition-colors hover:bg-ink/5 hover:text-ink"
        >
          <ArrowCounterClockwiseIcon class="size-3.5" />
          <span>{t('settingsNavigation.resetAll')}</span>
        </button>
      </div>

      <div class="flex flex-col divide-y divide-edge-muted overflow-hidden rounded-xl border border-edge-muted bg-panel">
        <For each={SECTION_QUICK_ORDER}>
          {(sectionId) => {
            const meta = () => SECTION_QUICK_META[sectionId];
            const sectionPrefs = () => prefs.getSectionPrefs(sectionId);
            const allTiles = () => getAllTilesForSection(sectionId);
            const isExpanded = () => expanded() === sectionId;
            const orderedTiles = () => {
              const ids = sectionPrefs().tileIds;
              const byId = new Map(allTiles().map((tile) => [tile.id, tile]));
              const enabled = ids
                .map((id) => byId.get(id))
                .filter((tile): tile is NonNullable<typeof tile> => !!tile);
              const enabledSet = new Set(ids);
              const disabled = allTiles().filter(
                (tile) => !enabledSet.has(tile.id)
              );
              return { enabled, disabled, enabledSet };
            };

            return (
              <div data-quick-settings-section={sectionId}>
                <div class="flex items-center justify-between gap-3 px-3.5 py-2.5">
                  <button
                    type="button"
                    aria-expanded={isExpanded()}
                    onClick={() => toggleExpand(sectionId)}
                    class="flex min-w-0 flex-1 items-center gap-2 text-left"
                  >
                    <span class="shrink-0 text-ink-muted">
                      <Show
                        when={isExpanded()}
                        fallback={<CaretDownIcon class="size-3.5" />}
                      >
                        <CaretUpIcon class="size-3.5" />
                      </Show>
                    </span>
                    <span class="min-w-0">
                      <span class="block truncate text-sm font-medium text-ink">
                        {meta().label}
                      </span>
                      <span class="block truncate text-xs text-ink-muted">
                        {meta().description}
                      </span>
                    </span>
                  </button>

                  <div class="flex shrink-0 items-center gap-2">
                    <span class="hidden text-[11px] text-ink-muted sm:inline">
                      {orderedTiles().enabled.length} / {allTiles().length}
                    </span>
                    <label class="inline-flex cursor-pointer items-center">
                      <input
                        type="checkbox"
                        aria-label={t('settingsNavigation.showBar', {
                          section: meta().label,
                        })}
                        checked={sectionPrefs().enabled}
                        onChange={(e) =>
                          prefs.setSectionEnabled(
                            sectionId,
                            e.currentTarget.checked
                          )
                        }
                        class="size-4 rounded border-edge-muted accent-accent"
                      />
                    </label>
                  </div>
                </div>

                <Show when={isExpanded()}>
                  <div class="border-t border-edge-muted bg-page/60 px-3.5 py-2.5">
                    <div class="mb-2 flex items-center justify-between gap-2">
                      <span class="text-xs text-ink-muted">
                        {t('settingsNavigation.sectionCards')}
                      </span>
                      <button
                        type="button"
                        onClick={() => prefs.resetSection(sectionId)}
                        class="text-[11px] text-ink-muted transition-colors hover:text-ink"
                      >
                        {t('settingsNavigation.resetSection')}
                      </button>
                    </div>

                    <div class="flex flex-col gap-1.5">
                      <For each={orderedTiles().enabled}>
                        {(tile, index) => (
                          <div class="flex items-center justify-between gap-2 rounded-lg border border-edge-muted bg-panel px-2.5 py-1.5">
                            <label class="flex min-w-0 flex-1 cursor-pointer items-center gap-2">
                              <input
                                type="checkbox"
                                checked
                                onChange={() =>
                                  prefs.toggleTile(sectionId, tile.id)
                                }
                                class="size-3.5 shrink-0 rounded border-edge-muted accent-accent"
                              />
                              <span class="min-w-0">
                                <span class="block truncate text-xs font-medium text-ink">
                                  {tile.title}
                                </span>
                                <span class="block truncate text-[11px] text-ink-muted">
                                  {tile.description}
                                </span>
                              </span>
                            </label>
                            <div class="flex shrink-0 items-center gap-1">
                              <button
                                type="button"
                                aria-label={t('settingsNavigation.raise', {
                                  card: tile.title,
                                })}
                                disabled={index() === 0}
                                onClick={() =>
                                  prefs.moveTile(sectionId, tile.id, 'up')
                                }
                                class="inline-flex size-6 items-center justify-center rounded-md border border-edge-muted text-ink-muted transition-colors hover:bg-ink/5 hover:text-ink disabled:cursor-not-allowed disabled:opacity-40"
                              >
                                <CaretUpIcon class="size-3" />
                              </button>
                              <button
                                type="button"
                                aria-label={t('settingsNavigation.lower', {
                                  card: tile.title,
                                })}
                                disabled={
                                  index() === orderedTiles().enabled.length - 1
                                }
                                onClick={() =>
                                  prefs.moveTile(sectionId, tile.id, 'down')
                                }
                                class="inline-flex size-6 items-center justify-center rounded-md border border-edge-muted text-ink-muted transition-colors hover:bg-ink/5 hover:text-ink disabled:cursor-not-allowed disabled:opacity-40"
                              >
                                <CaretDownIcon class="size-3" />
                              </button>
                            </div>
                          </div>
                        )}
                      </For>

                      <For each={orderedTiles().disabled}>
                        {(tile) => (
                          <div class="flex items-center justify-between gap-2 rounded-lg border border-dashed border-edge-muted bg-panel/60 px-2.5 py-1.5 opacity-80">
                            <label class="flex min-w-0 flex-1 cursor-pointer items-center gap-2">
                              <input
                                type="checkbox"
                                checked={false}
                                onChange={() =>
                                  prefs.toggleTile(sectionId, tile.id)
                                }
                                class="size-3.5 shrink-0 rounded border-edge-muted accent-accent"
                              />
                              <span class="min-w-0">
                                <span class="block truncate text-xs font-medium text-ink">
                                  {tile.title}
                                </span>
                                <span class="block truncate text-[11px] text-ink-muted">
                                  {tile.description}
                                </span>
                              </span>
                            </label>
                            <span class="shrink-0 text-[11px] text-ink-muted">
                              {t('settingsNavigation.hidden')}
                            </span>
                          </div>
                        )}
                      </For>
                    </div>
                  </div>
                </Show>
              </div>
            );
          }}
        </For>
      </div>
    </div>
  );
}
