import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, Checkbox, Spinner } from '@ui';
import { createUniqueId, For, Show } from 'solid-js';
import { errorText } from '../../components/labels';
import {
  type BotPartOffer,
  type BotUpdateOffer,
  type InstalledBot,
  partKey,
} from '../../core/bots';
import type { BotUpdates } from '../../primitives/bots';
import type { ExtensionsScreen } from '../../primitives/screen';
import { BotAvatar } from './bots-tab';

function withUpdate(screen: ExtensionsScreen): InstalledBot[] {
  return screen.bots.installed().filter((bot) => bot.update);
}

/** The Updates tab has bots to show and no extensions: "up to date" would be false. */
export function onlyBotUpdates(screen: ExtensionsScreen): boolean {
  return (
    screen.location.tab() === 'updates' &&
    screen.browse.view().t === 'empty' &&
    withUpdate(screen).length > 0
  );
}

function partName(offer: BotPartOffer): string {
  if (offer.part.kind === 'instructions')
    return t('extensions.bots_part_instructions');
  if (offer.part.kind === 'skills') return t('extensions.bots_part_skills');
  const name = offer.automationName ?? offer.part.id;
  return offer.added
    ? t('extensions.bots_part_newAutomation', { name })
    : t('extensions.bots_part_automation', { name });
}

function PartRow(props: {
  bot: InstalledBot;
  offer: BotPartOffer;
  updates: BotUpdates;
  disabled: boolean;
}) {
  return (
    <li
      class="flex min-w-0 flex-col gap-1"
      data-part={partKey(props.offer.part)}
    >
      <Checkbox
        checked={props.updates.isChosen(props.bot, props.offer.part)}
        disabled={props.disabled}
        onChange={(chosen: boolean) =>
          props.updates.choose(props.bot, props.offer.part, chosen)
        }
      >
        <Checkbox.Control />
        <Checkbox.Label class="text-sm text-ink">
          {partName(props.offer)}
        </Checkbox.Label>
      </Checkbox>
      <div class="flex flex-col gap-1 pl-6 text-xs text-ink-muted">
        <Show when={props.offer.changedByOwner}>
          <p>{t('extensions.bots_partChanged')}</p>
        </Show>
        <Show when={props.offer.part.kind === 'automation'}>
          <p>{t('extensions.bots_partAutomationOff')}</p>
        </Show>
        <Show when={props.offer.text}>
          {(text) => (
            <details>
              <summary class="cursor-pointer">
                {t('extensions.bots_partText')}
              </summary>
              <p class="mt-1 max-h-60 overflow-y-auto whitespace-pre-wrap rounded-md border border-edge-muted p-2 text-ink">
                {text()}
              </p>
            </details>
          )}
        </Show>
      </div>
    </li>
  );
}

function BotUpdate(props: {
  bot: InstalledBot;
  update: BotUpdateOffer;
  updates: BotUpdates;
}) {
  const headingId = createUniqueId();
  const saving = () => props.updates.saving() === props.bot.botId;
  const nothingChosen = () =>
    !props.update.parts.some((offer) =>
      props.updates.isChosen(props.bot, offer.part)
    );
  const apply = (choice: 'chosen' | 'none') => {
    const { name } = props.bot;
    fireAndForget(
      props.updates.apply(props.bot, choice).then((saved) => {
        if (!saved) return;
        toast.success(
          choice === 'chosen'
            ? t('extensions.bots_updateDone', { name })
            : t('extensions.bots_updateKept', { name })
        );
      }),
      'extensions'
    );
  };
  return (
    <section
      aria-labelledby={headingId}
      aria-busy={saving() ? 'true' : undefined}
      class="flex flex-col gap-3 rounded-lg border border-edge-muted p-3"
      data-testid="bot-update"
    >
      <div class="flex min-w-0 items-center gap-3">
        <BotAvatar src={props.bot.avatarUrl} class="size-8" />
        <div class="min-w-0">
          <h3 id={headingId} class="text-sm font-semibold text-ink">
            {t('extensions.bots_updateTitle', {
              name: props.bot.name,
              version: props.update.version,
            })}
          </h3>
          <p class="text-xs text-ink-muted">
            {t('extensions.bots_updateHint')}
          </p>
        </div>
      </div>
      <ul class="flex flex-col gap-3">
        <For each={props.update.parts}>
          {(offer) => (
            <PartRow
              bot={props.bot}
              offer={offer}
              updates={props.updates}
              disabled={saving()}
            />
          )}
        </For>
      </ul>
      <Show when={props.updates.failure(props.bot.botId)}>
        {(failure) => (
          <p role="alert" class="text-sm text-failure">
            {t('extensions.bots_updateFailed', {
              reason: errorText(failure().code),
            })}
          </p>
        )}
      </Show>
      <div class="flex flex-wrap items-center gap-2">
        <Button
          type="button"
          size="sm"
          variant="primary"
          disabled={saving() || nothingChosen()}
          onClick={() => apply('chosen')}
        >
          {t('extensions.bots_updateApply')}
        </Button>
        <Button
          type="button"
          size="sm"
          variant="ghost"
          disabled={saving()}
          onClick={() => apply('none')}
        >
          {t('extensions.bots_updateSkip')}
        </Button>
        <Show
          when={saving()}
          fallback={
            <span class="text-xs text-ink-muted">
              {t('extensions.bots_updateSkipHint')}
            </span>
          }
        >
          <Spinner size="sm" label={t('extensions.bots_updateSaving')} />
        </Show>
      </div>
    </section>
  );
}

/** What newer templates offer the person's bots, part by part. */
export function BotUpdatesList(props: { screen: ExtensionsScreen }) {
  const bots = () => withUpdate(props.screen);
  return (
    <Show when={bots().length > 0}>
      <div class="mb-5 flex flex-col gap-3">
        <h2 class="text-sm font-semibold text-ink">
          {t('extensions.bots_updates')}
        </h2>
        <For each={bots()}>
          {(bot) => (
            <Show when={bot.update}>
              {(update) => (
                <BotUpdate
                  bot={bot}
                  update={update()}
                  updates={props.screen.bots.updates}
                />
              )}
            </Show>
          )}
        </For>
      </div>
    </Show>
  );
}
