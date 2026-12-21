import {
  enableRoxOverhaulNav,
  enableRoxOverhaulSectionQuickBar,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { Match, Show, Switch } from 'solid-js';
import { NextMeetingCountdownSetting } from '../../../calendar/components/next-meeting-countdown-setting';
import { Appearance } from '../../Appearance';
import { NavigationAppearanceSection } from '../../components/navigation-appearance-section';
import { SectionQuickBarSettings } from '../../components/section-quick-bar-settings';
import { LanguageSettings } from '../../LanguageSettings';
import { SettingsPage, SettingsSection } from '../../primitives';
import { Shortcuts } from '../../Shortcuts';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type AppearanceHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 2 · Внешний вид и навигация: Темы · Навигация · Быстрые панели (16) · Язык и клавиши. */
export function AppearanceHubView(props: AppearanceHubViewProps) {
  const tabs = () => getVisibleSubTabs('appearance');

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch fallback={<Appearance />}>
          <Match when={props.subTab === 'themes'}>
            <Appearance />
          </Match>
          <Match when={props.subTab === 'navigation'}>
            <SettingsPage
              title="Навигация и рельс"
              description="Единый порядок разделов для Web, Desktop и мобильного дока, положение панели и плотность."
            >
              <Show when={isFeatureEnabled(enableRoxOverhaulNav)}>
                <SettingsSection title="Расположение, плотность и порядок">
                  <NavigationAppearanceSection />
                </SettingsSection>
              </Show>
              <NextMeetingCountdownSetting />
            </SettingsPage>
          </Match>
          <Match when={props.subTab === 'quickbars'}>
            <SettingsPage
              title="Быстрые панели разделов"
              description="Управляйте полосой быстрых действий и метрик сверху каждого из 16 экранов."
            >
              <Show when={isFeatureEnabled(enableRoxOverhaulSectionQuickBar)}>
                <SettingsSection>
                  <SectionQuickBarSettings />
                </SettingsSection>
              </Show>
            </SettingsPage>
          </Match>
          <Match when={props.subTab === 'language'}>
            <div class="flex h-full min-h-0 flex-col overflow-y-auto">
              <SettingsPage
                title="Язык и сочетания клавиш"
                description="Язык интерфейса и справочник горячих клавиш."
              >
                <LanguageSettings />
              </SettingsPage>
              <Show when={!isTouchDevice()}>
                <div class="-mt-16">
                  <Shortcuts />
                </div>
              </Show>
            </div>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
