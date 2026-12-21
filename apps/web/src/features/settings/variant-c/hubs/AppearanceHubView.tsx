import { t } from '@app/lib/i18n';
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
import {
  SettingsPage,
  SettingsScrollStack,
  SettingsSection,
} from '../../primitives';
import { Shortcuts } from '../../Shortcuts';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type AppearanceHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

/** Hub 2 · Appearance & Navigation: Themes · Navigation · Quick bars (16) · Language & shortcuts. */
export function AppearanceHubView(props: AppearanceHubViewProps) {
  const tabs = () =>
    getVisibleSubTabs('appearance', { isTouch: isTouchDevice() });

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch fallback={<Appearance section="themes" />}>
          <Match when={props.subTab === 'themes'}>
            <Appearance section="themes" />
          </Match>
          <Match when={props.subTab === 'navigation'}>
            <SettingsPage
              title={t('settingsNav.navTitle')}
              description={t('settingsNav.navDescription')}
            >
              <Show when={isFeatureEnabled(enableRoxOverhaulNav)}>
                <SettingsSection
                  title={t('settingsNav.navSectionTitle')}
                  target="Navigation"
                >
                  <NavigationAppearanceSection />
                </SettingsSection>
              </Show>
              <NextMeetingCountdownSetting />
            </SettingsPage>
          </Match>
          <Match when={props.subTab === 'quickbars'}>
            <SettingsPage
              title={t('settingsNav.quickbarsTitle')}
              description={t('settingsNav.quickbarsDescription')}
            >
              <Show when={isFeatureEnabled(enableRoxOverhaulSectionQuickBar)}>
                <SettingsSection target="Quick bars">
                  <SectionQuickBarSettings />
                </SettingsSection>
              </Show>
            </SettingsPage>
          </Match>
          <Match when={props.subTab === 'language'}>
            <SettingsScrollStack>
              <SettingsPage
                title={t('settingsNav.languageTitle')}
                description={t('settingsNav.languageDescription')}
              >
                <LanguageSettings />
              </SettingsPage>
              <Show when={!isTouchDevice()}>
                <Shortcuts />
              </Show>
            </SettingsScrollStack>
          </Match>
        </Switch>
      </div>
    </div>
  );
}
