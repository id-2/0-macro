import { useFeedStore } from '@app/features/feed/use-feed-store';
import {
  enableRoxOverhaulFeed,
  isFeatureEnabled,
} from '@core/constant/featureFlags';
import { Button, Tabs, ToggleSwitch } from '@ui';
import { Match, Show, Switch } from 'solid-js';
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

  return (
    <SettingsPage
      title="Лента Rox и запись"
      description="Настройки новостной ленты команды и вход в публичное планирование."
    >
      <Show when={isFeatureEnabled(enableRoxOverhaulFeed)}>
        <SettingsSection title="Новостная лента Rox">
          <SettingsCard>
            <SettingsRow
              label="Показывать на Главной"
              description="Включает боковую панель ленты новостей на стартовом экране."
            >
              <ToggleSwitch
                size="md"
                label="Показывать на Главной"
                labelClass="sr-only"
                checked={feed.state().showOnHome}
                onChange={(checked) => feed.setShowOnHome(checked)}
              />
            </SettingsRow>
            <SettingsRow
              label="Режим отображения"
              description="Выберите компактный RSS-список или карточки как в X."
            >
              <Tabs
                aria-label="Feed view mode"
                value={feed.state().viewMode}
                onChange={(val) =>
                  feed.setViewMode(val === 'rss' ? 'rss' : 'cards')
                }
                options={[
                  { value: 'rss', label: 'RSS' },
                  { value: 'cards', label: 'Карточки' },
                ]}
              />
            </SettingsRow>
            <SettingsRow
              label="Подписки на категории"
              description={`Выбрано категорий: ${feed.state().subscribedCategories.length}`}
            >
              <Button
                variant="secondary"
                size="sm"
                onClick={() => {
                  window.location.assign('/app/feed');
                }}
              >
                Открыть ленту →
              </Button>
            </SettingsRow>
          </SettingsCard>
        </SettingsSection>
      </Show>
      <SettingsSection title="Публичное планирование (/scheduling)">
        <SettingsCard>
          <SettingsRow
            label="Настройки записи на встречи"
            description="5 вкладок: Ссылки записи, Расписания доступности, Публичная страница, Бронирования и Аналитика."
          >
            <Button
              variant="secondary"
              size="sm"
              onClick={() => {
                window.location.assign('/app/scheduling');
              }}
            >
              Открыть /scheduling →
            </Button>
          </SettingsRow>
        </SettingsCard>
      </SettingsSection>
    </SettingsPage>
  );
}

/** Hub 5 · Команда и пространство: Общие · Участники · Теги · Лента Rox и запись. */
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
