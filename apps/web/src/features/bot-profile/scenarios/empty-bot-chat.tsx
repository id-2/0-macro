import { t } from '@app/lib/i18n';
import { lazyNamed } from '@core/util/lazyNamed';
import { Skeleton } from '@ui';
import { ErrorBoundary, Suspense } from 'solid-js';
import type { BotScenariosProps } from './bot-scenarios';

const BotScenarios = lazyNamed(() => import('./bot-scenarios'), 'BotScenarios');

/**
 * What a bot's chat offers before its first message. It loads apart from the
 * chat, and if it can't load it stays empty: the message field beside it works
 * either way.
 */
export function EmptyBotChat(props: BotScenariosProps) {
  return (
    <ErrorBoundary fallback={null}>
      <Suspense
        fallback={
          <Skeleton.Root label={t('botScenarios.loading')} class="w-full">
            <div class="grid gap-2">
              <Skeleton.Line size="title" width={160} />
              <Skeleton.Box radius="xl" class="h-28 w-full" />
              <Skeleton.Box radius="xl" class="h-28 w-full" />
            </div>
          </Skeleton.Root>
        }
      >
        <BotScenarios {...props} />
      </Suspense>
    </ErrorBoundary>
  );
}
