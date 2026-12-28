import { useFeed } from '@app/features/feed/context/feed-context';
import { useHomeLayout } from '@app/features/home/bento/use-home-layout';
import { t } from '@app/lib/i18n';
import { useOptionalSplitRouter } from '@app/lib/split-router';
import { toast } from '@core/component/Toast/Toast';
import {
  enableRoxOverhaulFeed,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { fireAndForget } from '@core/util/fireAndForget';
import { useNavigate } from '@solidjs/router';
import { Button, Tabs, ToggleSwitch } from '@ui';
import { type JSX, Match, Show, Switch } from 'solid-js';
import { useMobileSettings } from '../../context/mobile-settings';
import {
  SettingsCard,
  SettingsPage,
  SettingsRow,
  SettingsScrollStack,
  SettingsSection,
} from '../../primitives';
import {
  AccountScopeProvider,
  TeamWorkspace,
  useOptionalAccountScope,
} from '../../rox-account';
import { Tags } from '../../Tags';
import { TasksSettings } from '../../TasksSettings';
import { TeamPage } from '../../Team';
import { TeamGeneral } from '../../TeamGeneral';
import { TeamMembers } from '../../TeamMembers';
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

type TeamHubViewProps = {
  subTab: string;
  onSubTabChange: (subTab: string) => void;
  teamId?: string;
};

function FeedAndSchedulingPanel() {
  const feed = useFeed();
  const splitRouter = useOptionalSplitRouter();
  const navigate = useNavigate();
  const mobileSettings = useMobileSettings();
  const homeLayout = useHomeLayout();
  const feedOnHome = () =>
    homeLayout.visibleWidgets().some((widget) => widget.id === 'feed');

  const showFeedOnHome = (shown: boolean) => {
    homeLayout.toggleWidget('feed', shown);
    fireAndForget(
      homeLayout.save().catch(() => {
        homeLayout.cancel();
        toast.failure(t('home.saveFailed'));
      }),
      'settings-hub'
    );
  };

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
                checked={feedOnHome()}
                disabled={homeLayout.saving()}
                onChange={showFeedOnHome}
              />
            </SettingsRow>
            <SettingsRow
              label={t('settingsNav.teamFeedViewMode')}
              description={t('settingsNav.teamFeedViewModeDescription')}
            >
              <Tabs
                aria-label={t('settingsNav.teamFeedViewMode')}
                value={feed.session().settings.viewMode}
                onChange={(val) =>
                  feed.session().setViewMode(val === 'rss' ? 'rss' : 'cards')
                }
                options={[
                  { value: 'rss', label: t('settingsNav.teamFeedViewRss') },
                  { value: 'cards', label: t('settingsNav.teamFeedViewCards') },
                ]}
              />
            </SettingsRow>
            <SettingsRow
              label={t('settingsNav.teamFeedCategories')}
              description={
                feed.session().settings.categories.length > 0
                  ? t('settingsNav.teamFeedCategoriesCount', {
                      count: feed.session().settings.categories.length,
                    })
                  : t('settingsNav.teamFeedCategoriesAll')
              }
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

/** Hub 5 · Team & Workspace: General & Org · Members · Tags · Tasks · Rox feed & scheduling. */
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
            <TeamPage teamId={props.teamId}>
              {(team) => <TeamMembers team={team} />}
            </TeamPage>
          }
        >
          <Match when={props.subTab === 'general'}>
            <SettingsScrollStack>
              <TeamPage>{(team) => <TeamGeneral team={team} />}</TeamPage>
              <WithAccountScope>
                <TeamWorkspace />
              </WithAccountScope>
            </SettingsScrollStack>
          </Match>
          <Match when={props.subTab === 'members'}>
            <TeamPage teamId={props.teamId}>
              {(team) => <TeamMembers team={team} />}
            </TeamPage>
          </Match>
          <Match when={props.subTab === 'tags'}>
            <Tags />
          </Match>
          <Match when={props.subTab === 'tasks'}>
            <TasksSettings />
          </Match>
          <Match when={props.subTab === 'feed'}>
            <FeedAndSchedulingPanel />
          </Match>
        </Switch>
      </div>
    </div>
  );
}
