import { formatCompactRelativeTimestamp } from '@app/features/entity/utils/timestamp';
import { t } from '@app/lib/i18n';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import { Key } from '@solid-primitives/keyed';
import { Button, cn } from '@ui';
import { createSignal, createUniqueId, For, Show } from 'solid-js';
import { match } from 'ts-pattern';
import { EmptyLine, Loaded } from '../components/loaded';
import { useBotProfile } from '../context/bot-profile-context';
import type { ExternalAction, WorkItem, WorkStep } from '../core/activity';

function stepStatus(status: WorkStep['status']): string | undefined {
  return match(status)
    .with('completed', () => undefined)
    .with('running', () => t('botProfile.stepRunning'))
    .with('failed', () => t('botProfile.stepFailed'))
    .with('interrupted', () => t('botProfile.stepInterrupted'))
    .exhaustive();
}

/** The steps of one piece of work; read only while its row is open. */
function StepList(props: { sessionId: string }) {
  const { capabilities } = useBotProfile();
  const steps = capabilities.steps(() => props.sessionId);

  return (
    <section aria-label={t('botProfile.steps')} class="grid min-w-0 gap-1">
      <h4 class="text-xs font-medium text-ink-muted">
        {t('botProfile.steps')}
      </h4>
      <Loaded read={steps} label={t('botProfile.stepsLoading')}>
        {(all) => (
          <Show
            when={all().length > 0}
            fallback={<EmptyLine>{t('botProfile.stepsEmpty')}</EmptyLine>}
          >
            <ol class="grid max-h-80 min-w-0 gap-1 overflow-y-auto">
              <Key each={all()} by="id">
                {(step) => (
                  <li class="text-sm break-words text-ink">
                    {step().label}
                    <Show when={stepStatus(step().status)}>
                      {(status) => (
                        <span class="text-ink-muted">{` · ${status()}`}</span>
                      )}
                    </Show>
                  </li>
                )}
              </Key>
            </ol>
          </Show>
        )}
      </Loaded>
    </section>
  );
}

function allowedBy(action: ExternalAction): string | undefined {
  if (action.outcome === 'draft') return t('botProfile.sentDraft');
  if (action.requestId) return t('botProfile.sentByApproval');
  if (action.grantId) return t('botProfile.sentByGrant');
  return undefined;
}

function SentActions(props: { actions: readonly ExternalAction[] }) {
  return (
    <section aria-label={t('botProfile.sent')} class="grid min-w-0 gap-1">
      <h4 class="text-xs font-medium text-ink-muted">{t('botProfile.sent')}</h4>
      <ul class="grid min-w-0 gap-1">
        <For each={props.actions}>
          {(action) => (
            <li class="text-sm break-words text-ink">
              {action.summary}
              <Show when={allowedBy(action)}>
                {(reason) => (
                  <span class="text-ink-muted">{` · ${reason()}`}</span>
                )}
              </Show>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

/** One piece of the bot's work: a row that opens to its steps. */
export function WorkRow(props: { item: WorkItem }) {
  const { host } = useBotProfile();
  const [open, setOpen] = createSignal(false);
  const panelId = createUniqueId();
  const note = () =>
    [
      match(props.item.state)
        .with('waiting', () => t('botProfile.workWaiting'))
        .with('failed', () => t('botProfile.workFailed'))
        .with('running', 'finished', () => undefined)
        .exhaustive(),
      props.item.scheduled ? t('botProfile.scheduled') : undefined,
    ]
      .filter(Boolean)
      .join(' · ');

  return (
    <li class="min-w-0" data-work={props.item.id}>
      <button
        type="button"
        aria-expanded={open()}
        aria-controls={panelId}
        class="flex min-h-11 w-full min-w-0 items-center gap-3 rounded-lg px-4 py-2 text-left outline-none focus-visible:outline-2 focus-visible:outline-accent not-touch:hover:bg-hover"
        onClick={() => setOpen(!open())}
      >
        <span class="grid min-w-0 flex-1 gap-0.5">
          <span class="truncate text-sm font-medium text-ink">
            {props.item.title || t('botProfile.untitled')}
          </span>
          <Show when={note()}>
            <span class="truncate text-xs text-ink-muted">{note()}</span>
          </Show>
        </span>
        <span class="shrink-0 text-xs tabular-nums text-ink-muted">
          {formatCompactRelativeTimestamp(props.item.updatedAt)}
        </span>
        <CaretDownIcon
          class={cn(
            'size-3.5 shrink-0 text-ink-muted transition-[rotate] duration-200 motion-reduce:transition-none',
            open() && 'rotate-180'
          )}
        />
      </button>
      <Show when={open()}>
        <div id={panelId} class="grid min-w-0 gap-3 px-4 pt-1 pb-3">
          <StepList sessionId={props.item.id} />
          <Show when={props.item.actions.length > 0}>
            <SentActions actions={props.item.actions} />
          </Show>
          <div>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => host.openSession(props.item.id)}
            >
              {t('botProfile.openWork')}
            </Button>
          </div>
        </div>
      </Show>
    </li>
  );
}
