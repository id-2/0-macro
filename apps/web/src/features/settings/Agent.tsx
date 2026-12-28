import { t } from '@app/lib/i18n';
import { McpSetupCards } from '@core/component/AI/component/McpSetupCards';
import { OPEN } from '@core/constant/availability';
import { Badge } from '@ui';
import { Show } from 'solid-js';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from './primitives';

/**
 * The "MCP server" tab: setup instructions for pointing other agents and MCP
 * clients (Claude Code, Codex, IDEs, ...) at Macro's own MCP server. Managing
 * Macro's outbound connectors lives on the Integrations tab (see
 * `IntegrationsPage.tsx`). Until the server is open to the public there is
 * nothing to point a client at, so the page says so.
 */
export function Agent() {
  return (
    <SettingsPage
      title={t('settingsAgents.mcpServerTitle')}
      description={t('settingsAgents.mcpServerDescription')}
    >
      <SettingsSection title={t('settingsAgents.mcpConnectClient')}>
        <Show
          when={OPEN.mcp}
          fallback={
            <SettingsCard>
              <SettingsRow
                label={t('settingsAgents.mcpSoonLabel')}
                description={t('settingsAgents.mcpSoon')}
              >
                <Badge variant="secondary" size="sm">
                  {t('common.comingSoon')}
                </Badge>
              </SettingsRow>
            </SettingsCard>
          }
        >
          <McpSetupCards class="max-w-none" />
        </Show>
      </SettingsSection>
    </SettingsPage>
  );
}
