import { Match, Switch } from 'solid-js';
import { Admin } from '../Admin';
import type { SettingsHubId } from './hub-config';
import { AccountHubView } from './hubs/AccountHubView';
import { AiStudioHubView } from './hubs/AiStudioHubView';
import { AppearanceHubView } from './hubs/AppearanceHubView';
import { BillingHubView } from './hubs/BillingHubView';
import { CommunicationsHubView } from './hubs/CommunicationsHubView';
import { IntegrationsHubView } from './hubs/IntegrationsHubView';
import { NotificationsHubView } from './hubs/NotificationsHubView';
import { TeamHubView } from './hubs/TeamHubView';

type SettingsHubContentProps = {
  hub: SettingsHubId;
  subTab: string;
  onSubTabChange: (subTab: string) => void;
  phone?: boolean;
  teamId?: string;
};

/** Dispatches a Variant C hub id + subTab to its corresponding hub view. */
export function SettingsHubContent(props: SettingsHubContentProps) {
  return (
    <Switch
      fallback={
        <AccountHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
        />
      }
    >
      <Match when={props.hub === 'account'}>
        <AccountHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
        />
      </Match>
      <Match when={props.hub === 'appearance'}>
        <AppearanceHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
        />
      </Match>
      <Match when={props.hub === 'notifications'}>
        <NotificationsHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
        />
      </Match>
      <Match when={props.hub === 'billing'}>
        <BillingHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
        />
      </Match>
      <Match when={props.hub === 'team'}>
        <TeamHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
          teamId={props.teamId}
        />
      </Match>
      <Match when={props.hub === 'communications'}>
        <CommunicationsHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
          phone={props.phone}
        />
      </Match>
      <Match when={props.hub === 'ai'}>
        <AiStudioHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
        />
      </Match>
      <Match when={props.hub === 'integrations'}>
        <IntegrationsHubView
          subTab={props.subTab}
          onSubTabChange={props.onSubTabChange}
        />
      </Match>
      <Match when={props.hub === 'admin'}>
        <Admin />
      </Match>
    </Switch>
  );
}
