import { t } from '@app/lib/i18n';
import ClockIcon from '@icon/system/regular/clock.svg';
import XIcon from '@icon/system/regular/x.svg';
import { Button, EntityComposer } from '@ui';
import { children, type JSX, Show } from 'solid-js';
import { RoutineStart } from '../components/routine-start';
import type { RoutineTemplate } from '../core/routine-templates';

/**
 * New routine: describe it for AI to draft, pick a template, or start fresh.
 * It never edits a routine itself; each choice hands its first draft to the
 * new routine's page, which saves it.
 */
export function RoutineCreatorView(props: {
  templates: RoutineTemplate[];
  /** The description box; absent where AI drafting is unavailable. */
  describe?: JSX.Element;
  /** A draft under way, shown in place of the describe box and templates. */
  drafting?: JSX.Element;
  onBrowseDiscover?: () => void;
  onTemplate(template: RoutineTemplate): void;
  onStartFresh(): void;
  onClose(): void;
}) {
  const drafting = children(() => props.drafting);
  return (
    <EntityComposer.Root class="w-full h-auto max-h-[80vh]">
      <EntityComposer.Header class="items-start">
        <ClockIcon class="ml-2 mt-1 size-4 shrink-0 text-ink-muted" />
        <div class="flex min-w-0 flex-1 flex-col gap-0.5 px-1">
          <h2 class="text-base font-semibold tracking-[-0.01em] text-ink">
            {t('routinesUi.newRoutine')}
          </h2>
          <p class="text-sm text-ink-muted">
            {t('routinesUi.automateWorkYouRepeatAndKeepThings')}
          </p>
        </div>
        <Button variant="secondary" size="sm" onClick={props.onStartFresh}>
          {t('routinesUi.startFresh')}
        </Button>
        <Button
          size="icon-md"
          variant="ghost"
          aria-label={t('routinesUi.closeRoutineComposer')}
          onClick={() => props.onClose()}
        >
          <XIcon class="size-4 touch:size-6 shrink-0 pointer-events-none" />
        </Button>
      </EntityComposer.Header>
      <div class="min-h-0 flex-1 overflow-y-auto px-2 pt-2">
        <Show
          when={drafting()}
          fallback={
            <RoutineStart
              describe={props.describe}
              templates={props.templates}
              onTemplate={props.onTemplate}
              onBrowseDiscover={props.onBrowseDiscover}
            />
          }
        >
          <div class="grid min-w-0 pb-4">{drafting()}</div>
        </Show>
      </div>
    </EntityComposer.Root>
  );
}
