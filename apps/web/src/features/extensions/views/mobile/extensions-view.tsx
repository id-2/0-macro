import { t } from '@app/lib/i18n';
import { FloatRegion } from '@components/app/mobile/float-regions/FloatRegion';
import { MobileHeader } from '@components/app/mobile-header/mobile-header';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, Tabs, TextField } from '@ui';
import { For, Match, Show, Switch } from 'solid-js';
import {
  actionLabel,
  actionName,
  errorText,
  secondaryLabel,
} from '../../components/labels';
import { ProfilePicker } from '../../components/profile-picker';
import { StateBadge } from '../../components/state-badge';
import type { ExtensionsTab } from '../../core/route';
import type { ExtensionsScreen } from '../../primitives/screen';
import { CatalogResults } from '../shared/catalog-results';
import { ChangeDialog } from '../shared/change-dialog';
import { EnabledSwitch } from '../shared/enabled-switch';
import { PackageBanner, PackageSections } from '../shared/package-body';
import { ProfilesList } from '../shared/profiles-list';
import { RevokeConfirm } from '../shared/revoke-confirm';

const TAB_KEYS = {
  browse: 'extensions.tabBrowse',
  installed: 'extensions.tabInstalled',
  updates: 'extensions.tabUpdates',
  profiles: 'extensions.tabProfiles',
} as const;

/**
 * Touch: one pane. The list, or the open card in place with Back from the
 * shell. The card's main action floats in the accessory region above the
 * dock (N7); its other actions are plain rows at the end, no submenus.
 * Dialogs become sheets through `@ui` Dialog and ConfirmDialog (N5).
 */
export function MobileExtensionsView(props: { screen: ExtensionsScreen }) {
  const screen = () => props.screen;
  const tab = () => screen().location.tab();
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
  return (
    <div class="flex h-full min-h-0 flex-col pt-(--mobile-content-inset-top)">
      <MobileHeader>
        <MobileHeader.Title
          label={ready()?.card.name ?? t('extensions.title')}
        />
      </MobileHeader>
      <Switch>
        <Match when={screen().location.packageId()}>
          <div class="min-h-0 flex-1 overflow-y-auto px-4 pb-[calc(var(--safe-bottom,0px)+96px)]">
            <Switch>
              <Match when={screen().detail().t === 'loading'}>
                <p role="status" class="py-4 text-sm text-ink-muted">
                  {t('extensions.loading')}
                </p>
              </Match>
              <Match
                when={(() => {
                  const view = screen().detail();
                  return view.t === 'error' ? view : undefined;
                })()}
              >
                {(view) => (
                  <p role="alert" class="py-4 text-sm">
                    {errorText(view().failure.code)}
                  </p>
                )}
              </Match>
              <Match when={ready()}>
                {(view) => (
                  <article class="flex flex-col gap-4 py-3">
                    <div class="flex flex-wrap items-center gap-2">
                      <h1 class="text-lg font-semibold text-ink">
                        {view().card.name}
                      </h1>
                      <StateBadge state={view().card.state} />
                    </div>
                    <PackageBanner card={view().card} />
                    <EnabledSwitch
                      details={view().details}
                      name={view().card.name}
                      busy={busy() === view().card.id}
                      onChange={(enabled) =>
                        screen().setEnabled(view().card.id, enabled)
                      }
                    />
                    <PackageSections
                      details={view().details}
                      card={view().card}
                      permissions={view().permissions}
                      language={screen().language()}
                      revoke={screen().revoke}
                      checking={screen().checking()}
                      onRollback={() =>
                        screen().runSecondary(view().card, 'rollback')
                      }
                      onRecheck={() =>
                        fireAndForget(
                          screen().recheck(view().card.id),
                          'extensions'
                        )
                      }
                    />
                    <div class="flex flex-col gap-2">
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
                    </div>
                    <RevokeConfirm
                      flow={screen().revoke}
                      packageName={view().card.name}
                    />
                    <Show when={view().card.primary !== 'none'}>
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
                  </article>
                )}
              </Match>
            </Switch>
          </div>
        </Match>
        <Match when={true}>
          <div class="flex flex-col gap-3 px-4 pt-2">
            <Tabs
              aria-label={t('extensions.tabsLabel')}
              touch="pills"
              wrap
              options={(Object.keys(TAB_KEYS) as ExtensionsTab[]).map(
                (value) => ({ value, label: t(TAB_KEYS[value]) })
              )}
              value={tab()}
              onChange={(value) => screen().setTab(value)}
            />
            <ProfilePicker
              profiles={screen().profile.profiles()}
              selectedId={screen().profile.selected()?.id}
              onSelect={(id) => screen().profile.select(id)}
            />
            <Show when={tab() !== 'profiles'}>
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
                />
              </TextField>
            </Show>
          </div>
          <div class="min-h-0 flex-1 overflow-y-auto px-4 py-3 pb-[calc(var(--safe-bottom,0px)+24px)]">
            <Show
              when={tab() !== 'profiles'}
              fallback={
                <ProfilesList
                  profiles={screen().profile.profiles()}
                  selectedId={screen().profile.selected()?.id}
                  inUseId={undefined}
                  onManage={(id) => {
                    screen().profile.select(id);
                    screen().setTab('installed');
                  }}
                />
              }
            >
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
          </div>
        </Match>
      </Switch>
      <ChangeDialog
        flow={screen().change}
        packageName={screen().changeName()}
        profileName={screen().selectedProfile()?.name ?? ''}
        language={screen().language()}
      />
    </div>
  );
}
