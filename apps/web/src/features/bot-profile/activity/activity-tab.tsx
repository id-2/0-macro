import { SettingsRowsSkeleton } from '@app/features/settings/components/settings-skeletons';
import {
  SettingsCard,
  SettingsSection,
} from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import { createMemo, Show } from 'solid-js';
import { LoadFailed } from '../components/loaded';
import { useBotProfile } from '../context/bot-profile-context';
import { groupWork, type WorkItem } from '../core/activity';
import type { ProfileTabProps } from '../views/shared/tabs';
import { RequestList } from './request-list';
import { WorkRow } from './work-row';

function WorkList(props: { items: readonly WorkItem[] }) {
  return (
    <SettingsCard>
      <ul class="grid min-w-0">
        <Key each={props.items} by="id">
          {(item) => <WorkRow item={item()} />}
        </Key>
      </ul>
    </SettingsCard>
  );
}

/** What the bot needs from its owner, then what it is doing, then what it
 *  finished. */
export function ActivityTab(props: ProfileTabProps) {
  const { capabilities, host, slots } = useBotProfile();
  const source = capabilities.activity(() => props.bot.id);

  const requests = () => source.requests.data() ?? [];
  const work = createMemo(() =>
    groupWork({
      sessions: source.sessions.data() ?? [],
      requests: requests(),
      actions: source.actions.data() ?? [],
    })
  );
  const isWaiting = () =>
    source.proposalCount() + requests().length + work().waiting.length > 0;
  const reads = [source.requests, source.sessions, source.actions];
  const isLoading = () => reads.some((read) => read.status() === 'loading');
  const failedWork = () =>
    [source.sessions, source.actions].filter(
      (read) => read.status() === 'failed'
    );
  const isEmpty = () =>
    reads.every((read) => read.status() === 'ready') &&
    !isWaiting() &&
    !source.hasOlder() &&
    work().running.length + work().finished.length === 0;

  return (
    <>
      <Show when={source.requests.status() === 'failed'}>
        <LoadFailed
          message={t('botProfile.waitingUnknown')}
          onRetry={() => source.requests.retry()}
        />
      </Show>

      <section
        aria-label={t('botProfile.waiting')}
        class={isWaiting() ? 'grid min-w-0 gap-3' : 'contents'}
      >
        <Show when={isWaiting()}>
          <h2 class="text-base font-medium text-ink">
            {t('botProfile.waiting')}
          </h2>
        </Show>
        {/* Stays while nothing waits: it says what became of the last answer. */}
        <slots.Proposals botId={props.bot.id} />
        <RequestList
          requests={requests()}
          answer={source.answer}
          workOf={(sessionId) =>
            source.sessions.data()?.find(({ id }) => id === sessionId)
          }
          onOpenWork={(sessionId) => host.openSession(sessionId)}
        />
        <Show when={work().waiting.length > 0}>
          <WorkList items={work().waiting} />
        </Show>
      </section>

      <Show when={work().running.length > 0}>
        <SettingsSection title={t('botProfile.running')}>
          <WorkList items={work().running} />
        </SettingsSection>
      </Show>
      <Show when={work().finished.length > 0}>
        <SettingsSection title={t('botProfile.finished')}>
          <WorkList items={work().finished} />
        </SettingsSection>
      </Show>

      <Show when={isLoading()}>
        <SettingsRowsSkeleton
          label={t('botProfile.activityLoading')}
          count={4}
          control="none"
        />
      </Show>
      <Show when={failedWork().length > 0}>
        <LoadFailed
          onRetry={() => {
            for (const read of failedWork()) read.retry();
          }}
        />
      </Show>
      <Show when={isEmpty()}>
        <div role="status" class="grid gap-1 py-8 text-center">
          <p class="text-sm font-medium text-ink">
            {t('botProfile.activityEmpty')}
          </p>
          <p class="text-sm text-ink-muted">
            {t('botProfile.activityEmptyDescription')}
          </p>
        </div>
      </Show>
      <Show when={source.hasOlder()}>
        <div class="flex justify-center">
          <Button
            size="sm"
            variant="ghost"
            loading={source.loadingOlder()}
            onClick={() => source.loadOlder()}
          >
            {t('botProfile.showOlder')}
          </Button>
        </div>
      </Show>
    </>
  );
}
