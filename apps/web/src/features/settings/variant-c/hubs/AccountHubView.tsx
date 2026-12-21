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

/** Hub 1 · Аккаунт и доступ: Профиль · Безопасность и доступ · Приложения и обновления. */
export function AccountHubView(props: AccountHubViewProps) {
  const { openSettings } = useSettingsState();
  const isAvailable = useSettingsTabAvailable();
  const tabs = () => getVisibleSubTabs('account', { isMobile: isMobile() });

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
                <SettingsPage title="Персональные ключи API">
                  <SettingsSection>
                    <SettingsCard>
                      <SettingsRow
                        label={
                          <span class="inline-flex items-center gap-2">
                            <KeyIcon class="size-4 text-ink-muted" />
                            <span>Ключи API для скриптов и CI</span>
                          </span>
                        }
                        description="Выпуск и отзыв ключей находятся в разделе Интеграции и Dev."
                      >
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => openSettings('API Keys')}
                        >
                          Открыть ключи API →
                        </Button>
                      </SettingsRow>
                    </SettingsCard>
                  </SettingsSection>
                </SettingsPage>
              </Show>
            </SettingsScrollStack>
          </Match>
          <Match when={props.subTab === 'apps'}>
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
