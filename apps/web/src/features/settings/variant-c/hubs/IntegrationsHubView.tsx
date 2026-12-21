import { useSettingsState } from '@core/constant/SettingsState';
import { isMobile } from '@core/mobile/isMobile';
import { isNativeMobilePlatform } from '@core/mobile/isNativeMobilePlatform';
import { Button } from '@ui';
import { Match, Switch } from 'solid-js';
import { Agent } from '../../Agent';
import { ApiKeys } from '../../ApiKeys';
import { Bots } from '../../Bots';
import { IntegrationsPage } from '../../IntegrationsPage';
import { SettingsCard, SettingsRow, SettingsSection } from '../../primitives';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type IntegrationsHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 8 · Интеграции и Dev: Каталог интеграций · Сервер MCP Rox · Ключи API · Вебхук-боты. */
export function IntegrationsHubView(props: IntegrationsHubViewProps) {
  const { openSettings } = useSettingsState();
  const tabs = () =>
    getVisibleSubTabs('integrations', {
      isMobile: isMobile(),
      isNativeMobile: isNativeMobilePlatform(),
    });

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch fallback={<IntegrationsPage />}>
          <Match when={props.subTab === 'catalog'}>
            <IntegrationsPage />
          </Match>
          <Match when={props.subTab === 'mcp'}>
            <Agent />
          </Match>
          <Match when={props.subTab === 'keys'}>
            <ApiKeys />
          </Match>
          <Match when={props.subTab === 'bots'}>
            <div class="flex h-full min-h-0 flex-col overflow-y-auto">
              <Bots />
              <div class="mx-auto w-full max-w-[960px] px-12 pb-16 @max-[480px]/settings-page:px-4">
                <SettingsSection title="Нужен AI-агент?">
                  <SettingsCard>
                    <SettingsRow
                      label="Агенты и AI-коллеги"
                      description="Управляйте агентами с моделями, инструкциями и компьютерами в AI-студии."
                    >
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => openSettings('Agents')}
                      >
                        Открыть AI-студию →
                      </Button>
                    </SettingsRow>
                  </SettingsCard>
                </SettingsSection>
              </div>
            </div>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
