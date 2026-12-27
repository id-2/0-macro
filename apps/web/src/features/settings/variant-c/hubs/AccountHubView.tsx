import { AdditiveSlot } from '@app/lib/extension-host/views/extension-slot';
import { t } from '@app/lib/i18n';
import { useSettingsState } from '@core/constant/SettingsState';
import { useSettingsTabAvailable } from '@core/constant/settingsTabsConfig';
import { isMobile } from '@core/mobile/isMobile';
import KeyIcon from '@icon/system/regular/key.svg';
import { Button } from '@ui';
import { type JSX, Match, Show, Switch } from 'solid-js';
import { Account } from '../../Account';
import { AccountManagers } from '../../AccountManagers';
import { Downloads } from '../../Downloads';
import { NativeApp } from '../../NativeApp';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsScrollStack,
  SettingsSection,
} from '../../primitives';
import {
  AccountScopeProvider,
  Overview,
  ProfilePrivacy,
  SecurityDevices,
  StorageDrive,
  useOptionalAccountScope,
} from '../../rox-account';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

function WithAccountScope(props: { children: JSX.Element }) {
  const existing = useOptionalAccountScope();
  return (
    <Show
      when={existing}
      fallback={<AccountScopeProvider>{props.children}</AccountScopeProvider>}
    >
      {props.children}
    </Show>
  );
}

type AccountHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 1 · Account & Access: Overview · Profile · Privacy · Security · Storage · Apps. */
export function AccountHubView(props: AccountHubViewProps) {
  const { openSettings } = useSettingsState();
  const isAvailable = useSettingsTabAvailable();
  const hasApps = () => isAvailable('Downloads') || isAvailable('Native App');
  const tabs = () =>
    getVisibleSubTabs('account', { isMobile: isMobile(), hasApps: hasApps() });

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch
          fallback={
            <>
              <Account />
              <AdditiveSlot slot="settings-section" props={{}} />
            </>
          }
        >
          <Match when={props.subTab === 'overview'}>
            <WithAccountScope>
              <Overview onNavigateTab={(tab) => openSettings(tab)} />
            </WithAccountScope>
          </Match>
          <Match when={props.subTab === 'profile'}>
            <SettingsScrollStack>
              <Account />
              <AdditiveSlot slot="settings-section" props={{}} />
            </SettingsScrollStack>
          </Match>
          <Match when={props.subTab === 'privacy'}>
            <WithAccountScope>
              <ProfilePrivacy />
            </WithAccountScope>
          </Match>
          <Match when={props.subTab === 'security'}>
            <SettingsScrollStack>
              <WithAccountScope>
                <SecurityDevices />
              </WithAccountScope>
              <AccountManagers />
              <Show when={!isMobile() && isAvailable('API Keys')}>
                <SettingsPage title={t('settingsNav.accountApiKeysTitle')}>
                  <SettingsSection>
                    <SettingsCard>
                      <SettingsRow
                        label={
                          <span class="inline-flex items-center gap-2">
                            <KeyIcon class="size-4 text-ink-muted" />
                            <span>{t('settingsNav.accountApiKeysLabel')}</span>
                          </span>
                        }
                        description={t('settingsNav.accountApiKeysDescription')}
                      >
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => openSettings('API Keys')}
                        >
                          {t('settingsNav.accountApiKeysAction')}
                        </Button>
                      </SettingsRow>
                    </SettingsCard>
                  </SettingsSection>
                </SettingsPage>
              </Show>
            </SettingsScrollStack>
          </Match>
          <Match when={props.subTab === 'storage'}>
            <WithAccountScope>
              <StorageDrive />
            </WithAccountScope>
          </Match>
          <Match when={props.subTab === 'apps' && hasApps()}>
            <SettingsScrollStack>
              <Show when={isAvailable('Downloads')}>
                <Downloads />
              </Show>
              <Show when={isAvailable('Native App')}>
                <NativeApp />
              </Show>
            </SettingsScrollStack>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
