import { t } from '@app/lib/i18n';
import { useSettingsState } from '@core/constant/SettingsState';
import { Button } from '@ui';
import { type JSX, Match, Show, Switch } from 'solid-js';
import { Usage } from '../../../usage/usage';
import { Billing } from '../../Billing';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsScrollStack,
  SettingsSection,
} from '../../primitives';
import {
  AccountScopeProvider,
  InferenceUsage,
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

type BillingHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 4 · Billing & Usage: Plan · AI limits & Inference usage · Breakdown & computers. */
export function BillingHubView(props: BillingHubViewProps) {
  const { openSettings } = useSettingsState();
  const tabs = () => getVisibleSubTabs('billing');

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch fallback={<Billing section="plan" />}>
          <Match when={props.subTab === 'plan'}>
            <Billing section="plan" />
          </Match>
          <Match when={props.subTab === 'usage'}>
            <SettingsScrollStack>
              <Usage />
              <WithAccountScope>
                <InferenceUsage />
              </WithAccountScope>
            </SettingsScrollStack>
          </Match>
          <Match when={props.subTab === 'breakdown'}>
            <SettingsScrollStack>
              <Billing section="breakdown" />
              <SettingsPage title={t('settingsNav.billingQuickLinksTitle')}>
                <SettingsSection>
                  <SettingsCard>
                    <SettingsRow
                      label={t('settingsNav.billingTeamSeatsLabel')}
                      description={t('settingsNav.billingTeamSeatsDescription')}
                    >
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => openSettings('Team Members')}
                      >
                        {t('settingsNav.billingTeamSeatsAction')}
                      </Button>
                    </SettingsRow>
                    <SettingsRow
                      label={t('settingsNav.billingComputersLabel')}
                      description={t('settingsNav.billingComputersDescription')}
                    >
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => openSettings('Harness')}
                      >
                        {t('settingsNav.billingComputersAction')}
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
