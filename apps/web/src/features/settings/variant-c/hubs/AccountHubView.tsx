import { t } from '@app/lib/i18n';
import { useSettingsState } from '@core/constant/SettingsState';
import { useSettingsTabAvailable } from '@core/constant/settingsTabsConfig';
import { isMobile } from '@core/mobile/isMobile';
import KeyIcon from '@icon/system/regular/key.svg';
import { Button } from '@ui';
import { Match, Show, Switch } from 'solid-js';
import { Account } from '../../Account';
import { AccountManagers } from '../../AccountManagers';
import { DesktopApp } from '../../DesktopApp';
import { MobileApp } from '../../MobileApp';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsScrollStack,
  SettingsSection,
} from '../../primitives';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type AccountHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 1 · Account & Access: Profile · Security & access · Apps & updates. */
export function AccountHubView(props: AccountHubViewProps) {
  const { openSettings } = useSettingsState();
  const isAvailable = useSettingsTabAvailable();
  const hasApps = () => isAvailable('Desktop App') || isAvailable('Mobile App');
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
        <Switch fallback={<Account />}>
          <Match when={props.subTab === 'profile'}>
            <Account />
          </Match>
          <Match when={props.subTab === 'security'}>
            <SettingsScrollStack>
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
          <Match when={props.subTab === 'apps' && hasApps()}>
            <SettingsScrollStack>
              <Show when={isAvailable('Desktop App')}>
                <DesktopApp />
              </Show>
              <Show when={isAvailable('Mobile App')}>
                <MobileApp />
              </Show>
            </SettingsScrollStack>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
