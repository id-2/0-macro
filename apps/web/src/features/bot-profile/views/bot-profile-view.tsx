import { useViewTabHotkeys } from '@app/components/view-shell/use-view-tab-hotkeys';
import { t } from '@app/lib/i18n';
import { SplitBackButton } from '@components/app/split-layout/components/SplitBackButton';
import {
  splitRootScope,
  useSplitDisplayName,
  useSplitPanel,
} from '@components/app/split-layout/layoutUtils';
import ChatIcon from '@icon/system/regular/chat-circle.svg';
import { Button, Tabs } from '@ui';
import { Show } from 'solid-js';
import { BotPicture } from '../components/bot-picture';
import { BOT_PROFILE_TABS } from '../core/route';
import type { ProfileScreen } from '../primitives/profile-screen';
import { ProfileBody } from './shared/profile-body';
import { PROFILE_TABS, tabOptions } from './shared/tabs';

function ProfileTabs(props: { screen: ProfileScreen }) {
  const panel = useSplitPanel();
  let tabs: HTMLElement | undefined;
  if (panel)
    useViewTabHotkeys({
      scopeId: splitRootScope(panel),
      tabs: () => tabs,
      ids: () => BOT_PROFILE_TABS,
      activeId: () => props.screen.location.tab(),
      setActiveId: (tab) => props.screen.location.setTab(tab),
      label: (tab) => PROFILE_TABS[tab].label(),
    });

  return (
    <Tabs
      ref={(element) => {
        tabs = element;
      }}
      aria-label={t('botProfile.tabs')}
      size="sm"
      options={tabOptions()}
      value={props.screen.location.tab()}
      onChange={(tab) => props.screen.location.setTab(tab)}
    />
  );
}

/** Desktop: the bot, its tabs and its chat in one bar over the chosen tab. */
export function BotProfileView(props: { screen: ProfileScreen }) {
  if (useSplitPanel()) useSplitDisplayName(() => props.screen.title());

  return (
    <div class="flex h-full min-h-0 flex-col">
      <header class="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b border-edge-muted px-4 py-2">
        <SplitBackButton />
        <Show when={props.screen.bot()}>
          {(bot) => (
            <span class="block size-7 shrink-0">
              <BotPicture
                id={bot().id}
                name={bot().name}
                avatarUrl={bot().avatarUrl}
              />
            </span>
          )}
        </Show>
        <div class="flex min-w-0 items-baseline gap-2">
          <h1 class="truncate text-base font-semibold text-ink">
            {props.screen.title()}
          </h1>
          <Show when={props.screen.bot()}>
            {(bot) => (
              <span class="truncate text-sm text-ink-muted">
                @{bot().handle}
              </span>
            )}
          </Show>
        </div>
        <Show when={props.screen.bot()}>
          <ProfileTabs screen={props.screen} />
          <Button
            class="ml-auto"
            size="sm"
            variant="secondary"
            onClick={() => props.screen.openChat()}
          >
            <ChatIcon class="size-3.5" />
            {t('botProfile.openChat')}
          </Button>
        </Show>
      </header>
      <main class="min-h-0 flex-1 overflow-y-auto px-6 py-6">
        <ProfileBody screen={props.screen} />
      </main>
    </div>
  );
}
