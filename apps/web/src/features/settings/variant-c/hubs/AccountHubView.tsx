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
            <div class="flex h-full min-h-0 flex-col overflow-y-auto">
              <AccountManagers />
              <Show when={!isMobile() && isAvailable('API Keys')}>
                <div class="mx-auto w-full max-w-[960px] px-12 pb-16 @max-[480px]/settings-page:px-4">
                  <SettingsSection title="Персональные ключи API">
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
                </div>
              </Show>
            </div>
          </Match>
          <Match when={props.subTab === 'apps'}>
            <SettingsPage
              title="Приложения и обновления"
              description="Установленные клиенты Rox на компьютере и телефоне."
            >
              <Show when={isAvailable('Desktop App')}>
                <SettingsSection title="Приложение для ПК">
                  <div class="-m-4 overflow-hidden">
                    <DesktopApp />
                  </div>
                </SettingsSection>
              </Show>
              <Show when={isAvailable('Mobile App')}>
                <SettingsSection title="Мобильное приложение">
                  <div class="-m-4 overflow-hidden">
                    <MobileApp />
                  </div>
                </SettingsSection>
              </Show>
            </SettingsPage>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
