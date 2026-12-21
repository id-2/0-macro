import { useFeedStore } from '@app/features/feed/use-feed-store';
import { t } from '@app/lib/i18n';
import { useOptionalSplitRouter } from '@app/lib/split-router';
import {
  enableRoxOverhaulFeed,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { fireAndForget } from '@core/util/fireAndForget';
import { useNavigate } from '@solidjs/router';
import { Button, Tabs, ToggleSwitch } from '@ui';
import { Match, Show, Switch } from 'solid-js';
import { useMobileSettings } from '../../context/mobile-settings';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsSection,
} from '../../primitives';
import { Tags } from '../../Tags';
import { TeamPage } from '../../Team';
import { TeamGeneral } from '../../TeamGeneral';
import { TeamMembers } from '../../TeamMembers';
import { getVisibleSubTabs } from '../hub-config';
import { SettingsHubTabs } from '../SettingsHubTabs';

type TeamHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
};

function FeedAndSchedulingPanel() {
  const feed = useFeedStore();
  const splitRouter = useOptionalSplitRouter();
  const navigate = useNavigate();
  const mobileSettings = useMobileSettings();

  const openRoute = (path: '/feed' | '/scheduling') => {
    mobileSettings.close();
    if (splitRouter) {
      fireAndForget(splitRouter.navigate(path), 'settings-hub');
      return;
    }
    navigate(`/app${path}`);
  };

  return (
    <SettingsPage
      title={t('settingsNav.teamFeedTitle')}
      description={t('settingsNav.teamFeedDescription')}
    >
      <Show when={isFeatureEnabled(enableRoxOverhaulFeed)}>
        <SettingsSection
          title={t('settingsNav.teamFeedSectionTitle')}
          target="Rox feed"
        >
          <SettingsCard>
            <SettingsRow
              label={t('settingsNav.teamFeedShowOnHome')}
              description={t('settingsNav.teamFeedShowOnHomeDescription')}
            >
              <ToggleSwitch
                size="md"
                label={t('settingsNav.teamFeedShowOnHome')}
                labelClass="sr-only"
                checked={feed.state().showOnHome}
                onChange={(checked) => feed.setShowOnHome(checked)}
              />
            </SettingsRow>
            <SettingsRow
              label={t('settingsNav.teamFeedViewMode')}
              description={t('settingsNav.teamFeedViewModeDescription')}
            >
              <Tabs
                aria-label="Feed view mode"
                value={feed.state().viewMode}
                onChange={(val) =>
                  feed.setViewMode(val === 'rss' ? 'rss' : 'cards')
                }
                options={[
                  { value: 'rss', label: t('settingsNav.teamFeedViewRss') },
                  { value: 'cards', label: t('settingsNav.teamFeedViewCards') },
                ]}
              />
            </SettingsRow>
            <SettingsRow
              label={t('settingsNav.teamFeedCategories')}
              description={t('settingsNav.teamFeedCategoriesCount', {
                count: feed.state().subscribedCategories.length,
              })}
            >
              <Button
                variant="secondary"
                size="sm"
                onClick={() => openRoute('/feed')}
              >
                {t('settingsNav.teamFeedOpen')}
              </Button>
            </SettingsRow>
          </SettingsCard>
        </SettingsSection>
      </Show>
      <SettingsSection
        title={t('settingsNav.teamSchedulingSectionTitle')}
        target="Scheduling"
      >
        <SettingsCard>
          <SettingsRow
            label={t('settingsNav.teamSchedulingLabel')}
            description={t('settingsNav.teamSchedulingDescription')}
          >
            <Button
              variant="secondary"
              size="sm"
              onClick={() => openRoute('/scheduling')}
            >
              {t('settingsNav.teamSchedulingOpen')}
            </Button>
          </SettingsRow>
        </SettingsCard>
      </SettingsSection>
    </SettingsPage>
  );
}

/** Hub 5 · Team & Workspace: General · Members · Tags · Rox feed & scheduling. */
export function TeamHubView(props: TeamHubViewProps) {
  const tabs = () => getVisibleSubTabs('team');

  return (
    <div class="flex h-full min-h-0 flex-col bg-panel">
      <SettingsHubTabs
        tabs={tabs()}
        active={props.subTab}
        onSelect={props.onSubTabChange}
      />
      <div class="min-h-0 flex-1 overflow-hidden">
        <Switch
          fallback={
            <TeamPage>{(team) => <TeamMembers team={team} />}</TeamPage>
          }
        >
          <Match when={props.subTab === 'general'}>
            <TeamPage>{(team) => <TeamGeneral team={team} />}</TeamPage>
          </Match>
          <Match when={props.subTab === 'members'}>
            <TeamPage>{(team) => <TeamMembers team={team} />}</TeamPage>
          </Match>
          <Match when={props.subTab === 'tags'}>
            <Tags />
          </Match>
          <Match when={props.subTab === 'feed'}>
            <FeedAndSchedulingPanel />
          </Match>
        </Switch>
      </div>
    </div>
  );
}
