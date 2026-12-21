import { t } from '@app/lib/i18n';
import { useSettingsState } from '@core/constant/SettingsState';
import { isMobile } from '@core/mobile/isMobile';
import { isNativeMobilePlatform } from '@core/mobile/isNativeMobilePlatform';
import { Button } from '@ui';
import { Match, Switch } from 'solid-js';
import { Agent } from '../../Agent';
import { ApiKeys } from '../../ApiKeys';
import { Bots } from '../../Bots';
import { IntegrationsPage } from '../../IntegrationsPage';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsScrollStack,
  SettingsSection,
} from '../../primitives';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type IntegrationsHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 8 · Integrations & Dev: Catalog · Rox MCP server · API keys · Webhook bots. */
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
            <SettingsScrollStack>
              <Bots />
              <SettingsPage title={t('settingsNav.botsAgentTitle')}>
                <SettingsSection>
                  <SettingsCard>
                    <SettingsRow
                      label={t('settingsNav.botsAgentLabel')}
                      description={t('settingsNav.botsAgentDescription')}
                    >
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => openSettings('Agents')}
                      >
                        {t('settingsNav.botsAgentAction')}
                      </Button>
                    </SettingsRow>
                  </SettingsCard>
                </SettingsSection>
              </SettingsPage>
            </SettingsScrollStack>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
