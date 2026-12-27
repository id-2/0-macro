import { SettingsRowsSkeleton } from '@app/features/settings/components/settings-skeletons';
import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { type JSX, Match, Show, Switch } from 'solid-js';
import { Dynamic } from 'solid-js/web';
import { BrowserStatus } from '../../browser/browser-status';
import { LoadFailed } from '../../components/loaded';
import { useBotProfile } from '../../context/bot-profile-context';
import type { ProfileScreen } from '../../primitives/profile-screen';
import { PROFILE_TABS } from './tabs';

/** What is on, off or left undone about the bot, above every tab. */
function Notice(props: {
  title: string;
  description: string;
  children?: JSX.Element;
}) {
  return (
    <div
      role="status"
      class="flex min-w-0 flex-wrap items-center justify-between gap-3 rounded-xl border border-edge bg-surface px-4 py-3"
    >
      <div class="grid min-w-0 flex-1 basis-60 gap-0.5">
        <p class="text-sm font-medium break-words text-ink">{props.title}</p>
        <p class="text-sm text-ink-muted">{props.description}</p>
      </div>
      {props.children}
    </div>
  );
}

function PauseNotice(props: { screen: ProfileScreen; name: string }) {
  const pause = () => props.screen.pause;
  const description = () => {
    if (pause().unfinished() === 'pause')
      return t('botProfile.pauseUnfinished');
    return t('botProfile.pausedDescription');
  };

  return (
    <Switch>
      {/* On again, so no longer paused, but what it holds is not. */}
      <Match when={pause().unfinished() === 'resume'}>
        <Notice
          title={props.name}
          description={t('botProfile.resumeUnfinished')}
        >
          <Button
            size="sm"
            variant="secondary"
            disabled={pause().pending()}
            onClick={() => fireAndForget(pause().resume(), 'bot-profile')}
          >
            {t('botProfile.resume')}
          </Button>
        </Notice>
      </Match>
      <Match when={props.screen.bot()?.pausedAt}>
        <Notice
          title={t('botProfile.pausedTitle', { name: props.name })}
          description={description()}
        >
          <div class="flex flex-wrap gap-2">
            <Show when={pause().unfinished() === 'pause'}>
              <Button
                size="sm"
                variant="ghost"
                disabled={pause().pending()}
                onClick={() => fireAndForget(pause().pause(), 'bot-profile')}
              >
                {t('botProfile.pause')}
              </Button>
            </Show>
            <Button
              size="sm"
              variant="secondary"
              disabled={pause().pending()}
              onClick={() => fireAndForget(pause().resume(), 'bot-profile')}
            >
              {pause().pending()
                ? t('botProfile.resuming')
                : t('botProfile.resume')}
            </Button>
          </div>
        </Notice>
      </Match>
    </Switch>
  );
}

function DeletingNotice(props: { screen: ProfileScreen }) {
  const state = () => props.screen.deletion.state();
  const name = () => props.screen.title();

  return (
    <Show
      when={state().phase === 'unfinished'}
      fallback={
        <Notice
          title={t('botProfile.deletingTitle', { name: name() })}
          description={t('botProfile.deletingDescription')}
        />
      }
    >
      <Notice
        title={t('botProfile.deleteUnfinishedTitle', { name: name() })}
        description={t('botProfile.deleteUnfinishedDescription')}
      >
        <Button
          size="sm"
          variant="secondary"
          onClick={() =>
            fireAndForget(props.screen.deletion.start(name()), 'bot-profile')
          }
        >
          {t('botProfile.deleteFinish')}
        </Button>
      </Notice>
    </Show>
  );
}

/** The way to the bot's browser while one is open. */
function ProfileBrowser(props: { botId: string; name: string }) {
  const { capabilities } = useBotProfile();
  const source = capabilities.browser(() => props.botId);
  return <BrowserStatus source={source} botName={props.name} />;
}

/** The chosen tab under the bot's notices, or what stands in for the bot. */
export function ProfileBody(props: { screen: ProfileScreen }) {
  return (
    <div class="@container mx-auto flex w-full max-w-[760px] min-w-0 flex-col gap-6">
      <Switch>
        <Match when={props.screen.deletion.state().phase !== 'none'}>
          <DeletingNotice screen={props.screen} />
        </Match>
        <Match when={props.screen.bot()}>
          {(bot) => (
            <>
              <PauseNotice screen={props.screen} name={bot().name} />
              <Show when={bot().id} keyed>
                {(botId) => <ProfileBrowser botId={botId} name={bot().name} />}
              </Show>
              <Dynamic
                component={PROFILE_TABS[props.screen.location.tab()].Content}
                bot={bot()}
                source={props.screen.source}
                pause={props.screen.pause}
                deletion={props.screen.deletion}
              />
            </>
          )}
        </Match>
        <Match when={props.screen.source.bot.status() === 'loading'}>
          <SettingsRowsSkeleton
            label={t('botProfile.loading')}
            count={5}
            control="none"
          />
        </Match>
        <Match when={props.screen.source.bot.status() === 'failed'}>
          <LoadFailed
            message={t('botProfile.loadFailed')}
            onRetry={() => props.screen.source.bot.retry()}
          />
        </Match>
        <Match when={true}>
          <Notice
            title={t('botProfile.missing')}
            description={t('botProfile.missingDescription')}
          />
        </Match>
      </Switch>
    </div>
  );
}
