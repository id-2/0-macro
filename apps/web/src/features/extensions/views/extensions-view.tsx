import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { lazyNamed } from '@core/util/lazyNamed';
import ArrowLeftIcon from '@icon/system/regular/arrow-left.svg';
import { Button, Dropdown, Tabs, TextField } from '@ui';
import { createEffect, For, Match, Show, Suspense, Switch } from 'solid-js';
import { EditorialCollections } from '../components/editorial-collections';
import { EnterSafeModeButton } from '../components/enter-safe-mode-button';
import {
  actionLabel,
  actionName,
  errorText,
  secondaryLabel,
} from '../components/labels';
import { ManagedProfile } from '../components/managed-profile';
import { PlacesSwitcher } from '../components/places-switcher';
import { ProfilePicker } from '../components/profile-picker';
import { ThemeSelector } from '../components/theme-selector';
import type { ExtensionsTab } from '../core/route';
import type { ExtensionsScreen } from '../primitives/screen';
import { BotTemplateInstall } from './shared/bot-template-install';
import { BotUpdatesList, onlyBotUpdates } from './shared/bot-updates';
import { BotsTab } from './shared/bots-tab';
import { CatalogResults } from './shared/catalog-results';
import { ChangeDialog } from './shared/change-dialog';
import { EnabledSwitch } from './shared/enabled-switch';
import { PackageBanner, PackageSections } from './shared/package-body';
import { PackageHeader } from './shared/package-header';
import { PackageSkeleton } from './shared/package-skeleton';
import { ProfilesList } from './shared/profiles-list';
import { RevokeConfirm } from './shared/revoke-confirm';

const PluginGuide = lazyNamed(
  () => import('./shared/plugin-guide'),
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

function busyPackage(screen: ExtensionsScreen): string | undefined {
  const phase = screen.change.phase();
  return phase.t === 'planning' || phase.t === 'applying'
    ? phase.change.packageId
    : undefined;
}

/** Desktop: header with tabs, profile and search; results or the open card below. */
export function ExtensionsView(props: { screen: ExtensionsScreen }) {
  const screen = () => props.screen;
  const tab = () => screen().location.tab();
  const visibleTabs = () =>
    (Object.keys(TAB_KEYS) as ExtensionsTab[]).filter(
      (value) => value !== 'guide' || screen().guideEnabled()
    );
  let rootRef: HTMLDivElement | undefined;
  let listHeading: HTMLHeadingElement | undefined;
  let lastOpenedPackageId: string | undefined;
  let previousPackageId: string | undefined;

  createEffect(() => {
    const currentId = screen().location.packageId();
    if (currentId) {
      lastOpenedPackageId = currentId;
    } else if (previousPackageId) {
      const returnId = lastOpenedPackageId ?? previousPackageId;
      queueMicrotask(() => {
        const escapedId =
          typeof CSS !== 'undefined' && typeof CSS.escape === 'function'
            ? CSS.escape(returnId)
            : returnId.replace(/"/g, '\\"');
        const tileLink = rootRef?.querySelector<HTMLAnchorElement>(
          `[data-package="${escapedId}"] a`
        );
        if (tileLink) {
          tileLink.focus();
        } else {
          listHeading?.focus();
        }
      });
    }
    previousPackageId = currentId;
  });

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
      class="@container/extensions flex h-full min-h-0 flex-col"
    >
      <header class="flex flex-wrap items-center gap-3 border-b border-edge-muted px-4 py-3">
        {/* One h1 per screen (S1): the open card's name replaces it. */}
        <Show
          when={!screen().location.packageId()}
          fallback={
            <span class="text-base font-semibold text-ink">
              {t('extensions.title')}
            </span>
          }
        >
          <h1
            ref={listHeading}
            tabIndex={-1}
            class="text-base font-semibold text-ink outline-none"
          >
            {t('extensions.title')}
          </h1>
        </Show>
        <Tabs
          aria-label={t('extensions.tabsLabel')}
          size="md"
          wrap
          options={visibleTabs().map((value) => ({
            value,
            label: t(TAB_KEYS[value]),
          }))}
          value={tab()}
          onChange={(value) => screen().setTab(value)}
        />
        <div class="ml-auto flex min-w-0 flex-wrap items-center gap-3">
          {/* A bot is the person's own, so the Bots tab has no profile. */}
          <Show when={tab() !== 'bots'}>
            <ProfilePicker
              profiles={screen().profile.profiles()}
              selectedId={screen().profile.selected()?.id}
              onSelect={(id) => screen().profile.select(id)}
            />
          </Show>
          <EnterSafeModeButton />
          <Show when={tab() !== 'profiles' && tab() !== 'guide'}>
            <TextField
              class="w-80 max-w-full"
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
                  // Escape clears the query before it closes anything (K6).
                  if (event.key === 'Escape' && screen().location.search().q) {
                    event.stopPropagation();
                    screen().setQuery('');
                  }
                }}
              />
            </TextField>
          </Show>
        </div>
      </header>
      <main class="min-h-0 flex-1 overflow-y-auto px-4 py-4">
        <Switch>
          <Match when={tab() === 'bots' && screen().location.packageId()}>
            <BotTemplateInstall screen={screen()} />
          </Match>
          <Match when={tab() === 'bots'}>
            <BotsTab screen={screen()} columns="grid" />
          </Match>
          <Match when={screen().location.packageId()}>
            <Switch>
              <Match when={screen().detail().t === 'loading'}>
                <PackageSkeleton />
              </Match>
              <Match
                when={(() => {
                  const view = screen().detail();
                  return view.t === 'error' ? view : undefined;
                })()}
              >
                {(view) => (
                  <div role="alert" class="flex flex-col gap-1 text-sm">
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
              <Match
                when={(() => {
                  const view = screen().detail();
                  return view.t === 'ready' ? view : undefined;
                })()}
              >
                {(view) => (
                  <article class="mx-auto flex max-w-5xl flex-col gap-5">
                    <div>
                      <Button
                        type="button"
                        size="sm"
                        variant="ghost"
                        onClick={() => screen().back()}
                      >
                        <ArrowLeftIcon class="size-4" aria-hidden="true" />
                        {t('extensions.back')}
                      </Button>
                    </div>
                    <PackageHeader
                      card={view().card}
                      profileName={screen().selectedProfile()?.name}
                      onKeep={() => screen().setEnabled(view().card.id, true)}
                      banner={<PackageBanner card={view().card} />}
                      actions={
                        <>
                          <Show when={view().card.primary !== 'none'}>
                            <Button
                              type="button"
                              variant="primary"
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
                          </Show>
                          <Show when={view().card.secondary.length > 0}>
                            <Dropdown>
                              <Dropdown.Trigger
                                aria-label={t('extensions.cardActions', {
                                  name: view().card.name,
                                })}
                              >
                                {t('extensions.cardActionsShort')}
                              </Dropdown.Trigger>
                              <Dropdown.Content>
                                <For each={view().card.secondary}>
                                  {(action) => (
                                    <Dropdown.Item
                                      onSelect={() =>
                                        screen().runSecondary(
                                          view().card,
                                          action
                                        )
                                      }
                                    >
                                      {secondaryLabel(action)}
                                    </Dropdown.Item>
                                  )}
                                </For>
                              </Dropdown.Content>
                            </Dropdown>
                          </Show>
                          <EnabledSwitch
                            details={view().details}
                            name={view().card.name}
                            busy={busyPackage(screen()) === view().card.id}
                            onChange={(enabled) =>
                              screen().setEnabled(view().card.id, enabled)
                            }
                          />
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
                  </article>
                )}
              </Match>
            </Switch>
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
                busyPackageId={busyPackage(screen())}
                onOpen={(id) => screen().openPackage(id)}
                onAction={(card) => screen().runPrimary(card)}
                onRetry={() => screen().browse.retry()}
                columns="grid"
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
