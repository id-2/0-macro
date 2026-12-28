import '../../../src/index.css';
import { FeedContextProvider } from '@app/features/feed/context/feed-context';
import { FeedWidget } from '@app/features/feed/FeedWidget';
import { createFeedSession } from '@app/features/feed/primitives/feed-session';
import { HomeBentoView } from '@app/features/home/bento/HomeBentoView';
import {
  HomeWidgetFrame,
  HomeWidgetList,
} from '@app/features/home/bento/HomeWidgetFrame';
import type {
  HomeListState,
  HomeWidgetId,
} from '@app/features/home/bento/types';
import { AskRoxWidget } from '@app/features/home/bento/widgets/AskRoxWidget';
import {
  ShortcutsWidget,
  VideoLessonsWidget,
} from '@app/features/home/bento/widgets/LearningWidgets';
import { StatusWidget } from '@app/features/home/bento/widgets/StatusWidget';
import { macroDarkTheme } from '@app/features/theme/themes/rox-dark';
import { macroLightTheme } from '@app/features/theme/themes/rox-light';
import { applyTheme } from '@app/features/theme/utils/themeUtils';
import { setInterfaceLanguage, t } from '@app/lib/i18n';
import { queryClient } from '@queries/client';
import type { FeedPost, RoxFeedApi } from '@queries/rox-feed/rox-feed';
import { QueryClientProvider } from '@tanstack/solid-query';
import { createSignal } from 'solid-js';
import { render } from 'solid-js/web';

const params = new URLSearchParams(window.location.search);
const CHECKED_AT = new Date(2026, 11, 28, 1, 40);

const rows = (...labels: string[]): HomeListState => ({
  status: 'ready',
  checkedAt: CHECKED_AT,
  items: labels.map((label, index) => ({
    id: label,
    label,
    detail: `${index + 1} ч`,
    onClick: () => {},
  })),
});

/** Every list state Home can show, one widget each. */
const LISTS: Partial<Record<HomeWidgetId, HomeListState>> = {
  'recent-sessions': {
    ...rows('Сводка по релизу', 'Разбор писем', 'План на неделю'),
    items: [
      { id: 'a', label: 'Сводка по релизу', badge: 'В работе' },
      { id: 'b', label: 'Разбор писем', badge: 'Ждёт вас' },
      { id: 'c', label: 'План на неделю', detail: '3 ч' },
    ],
  },
  'my-tasks': rows(
    'Проверить раскладку главной на узком окне с очень длинным названием задачи, которое не помещается в одну строку',
    'Подготовить описание изменений'
  ),
  'team-online': {
    ...rows(),
    items: [
      { id: 'one', label: 'Первый участник (вы)', badge: 'В сети' },
      { id: 'two', label: 'Второй участник', detail: '3 ч', onClick: () => {} },
    ],
  },
  'team-chats': { status: 'loading', items: [] },
  'drive-pinned': { status: 'ready', items: [] },
  'agents-mail': { status: 'error', items: [], retry: () => {} },
};

const feedApi: Partial<RoxFeedApi> = {
  page: async () => [
    {
      id: 'post',
      title: 'Что нового на Главной',
      sourceName: 'Rox',
      publishedAt: CHECKED_AT.toISOString(),
      viewsCount: 0,
    } as FeedPost,
  ],
  categories: async () => [],
};

function FixtureFeed() {
  const session = createFeedSession('reader');
  return (
    <FeedContextProvider
      value={{
        userId: () => 'reader',
        session: () => session,
        api: feedApi as RoxFeedApi,
      }}
    >
      <HomeWidgetFrame id="feed">
        <FeedWidget onOpenFeed={() => {}} />
      </HomeWidgetFrame>
    </FeedContextProvider>
  );
}

function HomeFixture() {
  const [draft, setDraft] = createSignal('');
  const [sent, setSent] = createSignal('');
  const renderWidget = (id: HomeWidgetId) => {
    if (id === 'mac-status')
      return (
        <StatusWidget
          roxd={{
            machines: [
              {
                id: '1',
                name: 'Рабочий компьютер',
                place: 'own',
                connected: true,
              },
              {
                id: '2',
                name: 'Сервер сборки',
                place: 'team',
                connected: false,
              },
            ],
            failed: false,
            delayMs: 42,
            checkedAt: CHECKED_AT,
          }}
          agents={{ value: '2', checkedAt: CHECKED_AT }}
          tasks={{ value: '2', checkedAt: CHECKED_AT }}
          disk={{ value: '0 из 1 ТБ', checkedAt: CHECKED_AT }}
          onOpenRoxd={() => {}}
        />
      );
    if (id === 'ask-rox')
      return (
        <AskRoxWidget
          draft={draft()}
          onDraftChange={setDraft}
          onSubmit={setSent}
        />
      );
    if (id === 'shortcuts') return <ShortcutsWidget />;
    if (id === 'feed') return <FixtureFeed />;
    if (id === 'video-lessons') return <VideoLessonsWidget />;
    return (
      <HomeWidgetFrame
        id={id}
        checkedAt={CHECKED_AT}
        actions={[{ label: t('home.open'), onClick: () => {} }]}
      >
        <HomeWidgetList
          state={LISTS[id] ?? { status: 'ready', items: [] }}
          empty={t('home.pinsEmpty')}
          emptyAction={{ label: t('home.pinsAction'), onClick: () => {} }}
        />
      </HomeWidgetFrame>
    );
  };
  return (
    <div class="h-dvh">
      <HomeBentoView
        renderWidget={renderWidget}
        renderActivityDock={() => (
          <HomeWidgetList state={rows('Правка в документе')} empty="" />
        )}
      />
      <output class="sr-only">{sent()}</output>
    </div>
  );
}

setInterfaceLanguage('ru');
applyTheme(
  params.get('theme') === 'dark' ? macroDarkTheme.id : macroLightTheme.id
);
render(
  () => (
    <QueryClientProvider client={queryClient}>
      <HomeFixture />
    </QueryClientProvider>
  ),
  document.getElementById('root')!
);
