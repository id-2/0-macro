import { t } from '@app/lib/i18n';
import { Match, Switch } from 'solid-js';
import { CalendarSettings } from '../../../calendar/calendar-settings';
import { CrmSettings } from '../../../crm/crm-settings';
import { RoxMailboxSettings } from '../../email-rox-mailbox';
import { EmailSettings } from '../../email-settings';
import { SettingsPage } from '../../primitives';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type CommunicationsHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
  phone?: boolean;
};

/** Hub 6 · Email, Calendar & CRM: Accounts · Mail & signatures · Rox mailbox · Calendar · CRM. */
export function CommunicationsHubView(props: CommunicationsHubViewProps) {
  const tabs = () => getVisibleSubTabs('communications');

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch
          fallback={<EmailSettings displayOptions={false} section="accounts" />}
        >
          <Match when={props.subTab === 'accounts'}>
            <EmailSettings displayOptions={false} section="accounts" />
          </Match>
          <Match when={props.subTab === 'mail'}>
            <EmailSettings displayOptions={!props.phone} section="mail" />
          </Match>
          <Match when={props.subTab === 'rox-mail'}>
            <SettingsPage
              title={t('settingsNav.roxMailTitle')}
              description={t('settingsNav.roxMailDescription')}
            >
              <RoxMailboxSettings />
            </SettingsPage>
          </Match>
          <Match when={props.subTab === 'calendar'}>
            <CalendarSettings hideCountdown />
          </Match>
          <Match when={props.subTab === 'crm'}>
            <CrmSettings hideDuplicateBlockedDomains />
          </Match>
        </Switch>
      </div>
    </div>
  );
}
