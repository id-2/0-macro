import { t } from '@app/lib/i18n';
import { MobileHeader } from '@components/app/mobile-header/mobile-header';
import { useSplitPanel } from '@components/app/split-layout/layoutUtils';
import ChatIcon from '@icon/system/regular/chat-circle.svg';
import { Button, Tabs } from '@ui';
import { Show } from 'solid-js';
import type { ProfileScreen } from '../../primitives/profile-screen';
import { ProfileBody } from '../shared/profile-body';
import { tabOptions } from '../shared/tabs';

/** Touch: the pane's own header, then the tabs, which scroll with the page. */
export function MobileBotProfileView(props: { screen: ProfileScreen }) {
  const panel = useSplitPanel();

  return (
    <main class="h-full min-h-0 overflow-y-auto px-4 pt-[calc(var(--mobile-content-inset-top,0px)+0.5rem)] pb-[calc(var(--mobile-content-inset-bottom,0px)+2rem)]">
      <Show when={panel}>
        <MobileHeader
          trailing={
            <Show when={props.screen.bot()}>
              <Button
                variant="ghost"
                finish="island"
                size="icon-lg"
                aria-label={t('botProfile.openChat')}
                onClick={() => props.screen.openChat()}
              >
                <ChatIcon class="size-6" />
              </Button>
            </Show>
          }
        >
          <MobileHeader.Title label={props.screen.title()} />
        </MobileHeader>
      </Show>
      <h1 class="sr-only">{props.screen.title()}</h1>
      <Show when={props.screen.bot()}>
        <div class="pb-4">
          <Tabs
            aria-label={t('botProfile.tabs')}
            touch="pills"
            wrap
            options={tabOptions()}
            value={props.screen.location.tab()}
            onChange={(tab) => props.screen.location.setTab(tab)}
          />
        </div>
      </Show>
      <ProfileBody screen={props.screen} />
    </main>
  );
}
