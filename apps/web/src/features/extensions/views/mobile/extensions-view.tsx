import { t } from '@app/lib/i18n';
import { FloatRegion } from '@components/app/mobile/float-regions/FloatRegion';
import { MobileHeader } from '@components/app/mobile-header/mobile-header';
import { useSplitPanel } from '@components/app/split-layout/layoutUtils';
import { fireAndForget } from '@core/util/fireAndForget';
import { lazyNamed } from '@core/util/lazyNamed';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import { Button, Tabs, TextField } from '@ui';
import { createEffect, For, Match, Show, Suspense, Switch } from 'solid-js';
import { EditorialCollections } from '../../components/editorial-collections';
import { EnterSafeModeButton } from '../../components/enter-safe-mode-button';
import {
  actionLabel,
  actionName,
  errorText,
  secondaryLabel,
} from '../../components/labels';
import { ManagedProfile } from '../../components/managed-profile';
import { PlacesSwitcher } from '../../components/places-switcher';
import { ProfilePicker } from '../../components/profile-picker';
import { ThemeSelector } from '../../components/theme-selector';
import type { ExtensionsTab } from '../../core/route';
import type { ExtensionsScreen } from '../../primitives/screen';
import { BotTemplateInstall } from '../shared/bot-template-install';
import { BotUpdatesList, onlyBotUpdates } from '../shared/bot-updates';
import { BotsTab } from '../shared/bots-tab';
import { CatalogResults } from '../shared/catalog-results';
import { ChangeDialog } from '../shared/change-dialog';
import { EnabledSwitch } from '../shared/enabled-switch';
import { PackageBanner, PackageSections } from '../shared/package-body';
import { PackageHeader } from '../shared/package-header';
import { PackageSkeleton } from '../shared/package-skeleton';
import { ProfilesList } from '../shared/profiles-list';
import { RevokeConfirm } from '../shared/revoke-confirm';

const PluginGuide = lazyNamed(
  () => import('../shared/plugin-guide'),
  'PluginGuide'
);

const TAB_KEYS = {
  browse: 'extensions.tabBrowse',
  bots: 'extensions.tabBots',
  installed: 'extensions.tabInstalled',
  updates: 'extensions.tabUpdates',
  profiles: 'extensions.tabProfiles',
  guide: 'extensions.tabGuide',
} as const;

/**
 * Touch: one pane. The list, or the open card in place with Back from the
 * shell. The card's main action floats in the accessory region above the
 * dock (N7); its other actions are plain buttons under the title, no submenus.
 * Dialogs become sheets through `@ui` Dialog and ConfirmDialog (N5).
 */
export function MobileExtensionsView(props: { screen: ExtensionsScreen }) {
  const screen = () => props.screen;
  const panel = useSplitPanel();
  const tab = () => screen().location.tab();
  const visibleTabs = () =>
    (Object.keys(TAB_KEYS) as ExtensionsTab[]).filter(
      (value) => value !== 'guide' || screen().guideEnabled()
    );
  const ready = () => {
    const view = screen().detail();
    return view.t === 'ready' ? view : undefined;
  };
  const busy = () => {
    const phase = screen().change.phase();
    return phase.t === 'planning' || phase.t === 'applying'
      ? phase.change.packageId
      : undefined;
  };
  let rootRef: HTMLDivElement | undefined;
  createEffect(() => {
    const section = screen().location.search().section;
    if (screen().detail().t !== 'ready' || !section) return;
    queueMicrotask(() => {
      const target = rootRef?.querySelector<HTMLElement>(
        `#${section}-title, [data-section="${section}"]`
      );
      if (target && typeof target.scrollIntoView === 'function') {
        target.scrollIntoView({ block: 'start' });
      }
      target?.focus();
    });
  });
  return (
    <div
      ref={rootRef}
      class={
        panel
          ? 'flex h-full min-h-0 flex-col pt-(--mobile-content-inset-top)'
          : 'flex h-full min-h-0 flex-col'
      }
    >
      <Show
        when={panel}
        fallback={
          <header class="flex shrink-0 items-center gap-2 border-b border-edge-muted px-4 py-3">
            <Show when={screen().location.packageId()}>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                onClick={() => screen().back()}
              >
                <ArrowLeftIcon class="size-4" aria-hidden="true" />
                {t('extensions.back')}
              </Button>
            </Show>
            <Show
              when={!screen().location.packageId()}
              fallback={
                <span class="truncate text-base font-semibold text-ink">
                  {ready()?.card.name ?? t('extensions.title')}
                </span>
              }
            >
              <h1 class="truncate text-base font-semibold text-ink">
                {t('extensions.title')}
              </h1>
            </Show>
          </header>
        }
      >
        <MobileHeader>
          <MobileHeader.Title
            label={ready()?.card.name ?? t('extensions.title')}
          />
        </MobileHeader>
        <Show when={!screen().location.packageId()}>
          <h1 class="sr-only">{t('extensions.title')}</h1>
        </Show>
      </Show>
      <Switch>
        <Match when={tab() === 'bots' && screen().location.packageId()}>
          <main class="min-h-0 flex-1 overflow-y-auto px-4 py-3 pb-[calc(max(var(--safe-bottom,0px),var(--mobile-content-inset-bottom,0px))+24px)]">
            <BotTemplateInstall screen={screen()} backInShell />
          </main>
        </Match>
        <Match when={screen().location.packageId()}>
          <main class="min-h-0 flex-1 overflow-y-auto px-4 pb-[calc(max(var(--safe-bottom,0px),var(--mobile-content-inset-bottom,0px))+24px)]">
            <Switch>
              <Match when={screen().detail().t === 'loading'}>
                <div class="py-4">
                  <PackageSkeleton />
                </div>
              </Match>
              <Match
                when={(() => {
                  const view = screen().detail();
                  return view.t === 'error' ? view : undefined;
                })()}
              >
                {(view) => (
                  <div role="alert" class="flex flex-col gap-1 py-4 text-sm">
                    <Show
                      when={view().failure.code !== 'unknown_package'}
                      fallback={<p>{t('extensions.detailNotFound')}</p>}
                    >
                      <p>{t('extensions.detailLoadFailed')}</p>
                      <p>{errorText(view().failure.code)}</p>
                    </Show>
                  </div>
                )}
              </Match>
              <Match when={ready()}>
                {(view) => (
                  <article class="flex flex-col gap-4 py-3">
                    <PackageHeader
                      card={view().card}
                      profileName={screen().selectedProfile()?.name}
                      onKeep={() => screen().setEnabled(view().card.id, true)}
                      banner={<PackageBanner card={view().card} />}
                      actions={
                        <>
                          <EnabledSwitch
                            details={view().details}
                            name={view().card.name}
                            busy={busy() === view().card.id}
                            onChange={(enabled) =>
                              screen().setEnabled(view().card.id, enabled)
                            }
                          />
                          <For each={view().card.secondary}>
                            {(action) => (
                              <Button
                                type="button"
                                variant="secondary"
                                onClick={() =>
                                  screen().runSecondary(view().card, action)
                                }
                              >
                                {secondaryLabel(action)}
                              </Button>
                            )}
                          </For>
                        </>
                      }
                    />
                    <PackageSections
                      details={view().details}
                      card={view().card}
                      permissions={view().permissions}
                      language={screen().language()}
                      revoke={screen().revoke}
                      checking={screen().checking()}
                      suspended={screen().isSuspended(view().card.id)}
                      contributionToggles={screen().contributionToggles()}
                      busyContributionId={screen().busyContributionId()}
                      onToggleContribution={(id, disabled) =>
                        screen().setContributionToggle(id, disabled)
                      }
                      onRollback={() =>
                        screen().runSecondary(view().card, 'rollback')
                      }
                      onRecheck={() =>
                        fireAndForget(
                          screen().recheck(view().card.id),
                          'extensions'
                        )
                      }
                      onResume={() => screen().resume(view().card.id)}
                    />
                    <RevokeConfirm
                      flow={screen().revoke}
                      packageName={view().card.name}
                    />
                    <Show when={view().card.primary !== 'none'}>
                      <Show
                        when={panel}
                        fallback={
                          <Button
                            type="button"
                            variant="primary"
                            class="w-full"
                            disabled={view().card.primaryDisabled}
                            aria-describedby={
                              view().card.state === 'unsupported'
                                ? `unsupported-${view().card.id}`
                                : undefined
                            }
                            aria-label={actionName(
                              view().card.primary,
                              view().card.name
                            )}
                            onClick={() => screen().runPrimary(view().card)}
                          >
                            {actionLabel(view().card.primary)}
                          </Button>
                        }
                      >
                        <FloatRegion region="accessory">
                          <div class="pointer-events-auto px-(--mobile-chrome-gutter)">
                            <Button
                              type="button"
                              variant="primary"
                              class="w-full"
                              disabled={view().card.primaryDisabled}
                              aria-describedby={
                                view().card.state === 'unsupported'
                                  ? `unsupported-${view().card.id}`
                                  : undefined
                              }
                              aria-label={actionName(
                                view().card.primary,
                                view().card.name
                              )}
                              onClick={() => screen().runPrimary(view().card)}
                            >
                              {actionLabel(view().card.primary)}
                            </Button>
                          </div>
                        </FloatRegion>
                      </Show>
                    </Show>
                  </article>
                )}
              </Match>
            </Switch>
          </main>
        </Match>
        <Match when={true}>
          <div class="flex flex-col gap-3 px-4 pt-2">
            {/* One row each: they scroll sideways and leave the height to the cards. */}
            <div class="-mx-4 overflow-x-auto px-4 scrollbar-hidden">
              <Tabs
                aria-label={t('extensions.tabsLabel')}
                touch="pills"
                wrap
                class="w-max"
                options={visibleTabs().map((value) => ({
                  value,
                  label: t(TAB_KEYS[value]),
                }))}
                value={tab()}
                onChange={(value) => screen().setTab(value)}
              />
            </div>
            <div class="-mx-4 overflow-x-auto px-4 scrollbar-hidden">
              <div class="flex w-max items-center gap-2">
                <Show when={tab() !== 'bots'}>
                  <ProfilePicker
                    profiles={screen().profile.profiles()}
                    selectedId={screen().profile.selected()?.id}
                    onSelect={(id) => screen().profile.select(id)}
                  />
                </Show>
                <EnterSafeModeButton />
              </div>
            </div>
            <Show when={tab() !== 'profiles' && tab() !== 'guide'}>
              <TextField
                value={screen().location.search().q ?? ''}
                onChange={(value: string) => screen().setQuery(value)}
              >
                <TextField.Label class="sr-only">
                  {t('extensions.searchLabel')}
                </TextField.Label>
                <TextField.Input
                  type="search"
                  placeholder={t('extensions.searchPlaceholder')}
                  onKeyDown={(event: KeyboardEvent) => {
                    if (
                      event.key === 'Escape' &&
                      screen().location.search().q
                    ) {
                      event.stopPropagation();
                      screen().setQuery('');
                    }
                  }}
                />
              </TextField>
            </Show>
          </div>
          <main class="min-h-0 flex-1 overflow-y-auto px-4 py-3 pb-[calc(max(var(--safe-bottom,0px),var(--mobile-content-inset-bottom,0px))+24px)]">
            <Switch>
              <Match when={tab() === 'bots'}>
                <BotsTab screen={screen()} columns="list" />
              </Match>
              <Match when={tab() === 'profiles'}>
                <ProfilesList
                  profiles={screen().profile.profiles()}
                  selectedId={screen().profile.selected()?.id}
                  inUseId={screen().profile.inUse()?.id}
                  packs={screen().packs()}
                  busyPackId={screen().busyPackId()}
                  onManage={(id) => {
                    screen().profile.select(id);
                    screen().setTab('installed');
                  }}
                  onInstallPack={(packId) => screen().installPack(packId)}
                  themeSlot={
                    <ThemeSelector
                      active={screen().activeTheme()}
                      options={[]}
                      busy={screen().busyTheme()}
                      onSelect={(option) =>
                        screen().setActiveTheme({
                          packageId: option.packageId,
                          themeId: option.themeId,
                          tokens: option.tokens,
                        })
                      }
                      onReset={() =>
                        screen().setActiveTheme({
                          packageId: null,
                          themeId: null,
                          tokens: screen().activeTheme()?.tokens ?? {},
                        })
                      }
                    />
                  }
                />
              </Match>
              <Match when={tab() === 'guide'}>
                <Suspense
                  fallback={
                    <p role="status" class="text-sm text-ink-muted">
                      {t('extensions.loading')}
                    </p>
                  }
                >
                  <PluginGuide />
                </Suspense>
              </Match>
              <Match when={true}>
                <Show when={tab() === 'browse'}>
                  <EditorialCollections
                    selected={screen().collection()}
                    onSelect={(id) => screen().setCollection(id)}
                  />
                </Show>
                <Show when={tab() === 'installed'}>
                  <Show when={screen().selectedProfile()}>
                    {(profile) => (
                      <ManagedProfile
                        profile={profile()}
                        inUse={screen().profile.inUse()}
                        composition={screen().composition()}
                        onShowAll={() => screen().setTab('profiles')}
                      />
                    )}
                  </Show>
                </Show>
                <Show when={tab() === 'updates'}>
                  <BotUpdatesList screen={screen()} />
                </Show>
                <Show when={!onlyBotUpdates(screen())}>
                  <CatalogResults
                    view={screen().browse.view()}
                    tab={tab()}
                    busyPackageId={busy()}
                    onOpen={(id) => screen().openPackage(id)}
                    onAction={(card) => screen().runPrimary(card)}
                    onRetry={() => screen().browse.retry()}
                    columns="list"
                  />
                </Show>
                <Show when={tab() === 'installed'}>
                  <PlacesSwitcher
                    entries={screen().slotHolders()}
                    busyKey={screen().busySlotKey()}
                    onChange={(slotId, qualifier, choice) =>
                      screen().setSlotHolder(slotId, qualifier, choice)
                    }
                  />
                </Show>
              </Match>
            </Switch>
          </main>
        </Match>
      </Switch>
      <ChangeDialog
        flow={screen().change}
        packageName={screen().changeName()}
        versions={screen().changeVersions()}
        profileName={screen().selectedProfile()?.name ?? ''}
        language={screen().language()}
      />
    </div>
  );
}
