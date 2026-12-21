import { useSettingsState } from '@core/constant/SettingsState';
import { Button } from '@ui';
import { Match, Switch } from 'solid-js';
import { Usage } from '../../../usage/usage';
import { Billing } from '../../Billing';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsScrollStack,
  SettingsSection,
} from '../../primitives';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type BillingHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 4 · Тариф, лимиты и оплата: Подписка · AI-лимиты и кредиты · Детализация и компьютеры. */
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
            <Usage />
          </Match>
          <Match when={props.subTab === 'breakdown'}>
            <SettingsScrollStack>
              <Billing section="breakdown" />
              <SettingsPage title="Быстрые переходы">
                <SettingsSection>
                  <SettingsCard>
                    <SettingsRow
                      label="Места команды (Pro / Max)"
                      description="Назначайте тариф каждому участнику команды."
                    >
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => openSettings('Team Members')}
                      >
                        Участники →
                      </Button>
                    </SettingsRow>
                    <SettingsRow
                      label="Компьютеры Rox"
                      description="Управляйте запущенными облачными машинами в AI-студии."
                    >
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => openSettings('Harness')}
                      >
                        Машины →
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
