import { t } from '@app/lib/i18n';
import { EntityIcon } from '@core/component/EntityIcon';
import {
  ShareCard,
  ShareDialogFrame,
  ShareDialogTitle,
} from '@core/component/TopBar/ShareDialogFrame';
import { isMobile } from '@core/mobile/isMobile';
import CopyIcon from '@icon/system/regular/copy.svg';
import type { RoutineTemplate } from '@service-scheduled-action/generated/schemas';
import { Button, CopyButton, cn } from '@ui';
import { type JSX, Show } from 'solid-js';

/**
 * A routine's Share menu. Sending it or copying its link shares the routine's
 * current setup; each person who opens it can activate their own copy.
 */
export function ShareRoutineDialog(props: {
  open: boolean;
  onOpenChange(open: boolean): void;
  name: string;
  /** `undefined` while loading, `null` when not shared yet. */
  template: RoutineTemplate | null | undefined;
  pending: boolean;
  onCopyLink(): Promise<boolean>;
  onStopSharing(): void;
  /** The standard send form: recipients, optional message, Share. */
  send: JSX.Element;
  /** The send form's submit, which phones show beside the title. */
  sendAction?: { canSubmit(): boolean; submit(): void };
}) {
  const shared = () => Boolean(props.template);
  return (
    <ShareDialogFrame open={props.open} onOpenChange={props.onOpenChange}>
      <ShareCard
        header={
          <div class="flex w-full min-w-0 items-center justify-between gap-2">
            <ShareDialogTitle
              icon={
                <EntityIcon targetType="routine" size="sm" class="shrink-0" />
              }
              name={props.name}
            />
            <Show when={isMobile() && props.sendAction}>
              {(action) => (
                <Button
                  variant="primary"
                  size="sm"
                  class="shrink-0"
                  disabled={!action().canSubmit()}
                  onClick={() => action().submit()}
                >
                  {t('routinesUi.share')}
                </Button>
              )}
            </Show>
          </div>
        }
      >
        {props.send}
      </ShareCard>
      <ShareCard>
        <div class="flex flex-col gap-3 p-4 text-sm text-ink">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div class="flex items-center gap-2">
              <span class="font-medium">
                {t('routinesUi.anyoneWithTheLink')}
              </span>
              <div
                class={cn(
                  'flex items-center justify-center rounded-xl border px-2 py-0.5',
                  shared()
                    ? 'border-accent/30 bg-accent/10 text-accent'
                    : 'border-edge-muted bg-edge-muted text-ink-extra-muted'
                )}
              >
                <span class="text-xs font-medium whitespace-nowrap">
                  {shared() ? t('routinesUi.shared') : t('routinesUi.justMe')}
                </span>
              </div>
            </div>
            <div class="flex items-center gap-2">
              <Show when={shared()}>
                <Button
                  variant="ghost"
                  disabled={props.pending}
                  onClick={() => props.onStopSharing()}
                >
                  {t('routinesUi.stopSharing')}
                </Button>
              </Show>
              <CopyButton
                variant="secondary"
                disabled={props.pending || props.template === undefined}
                onClick={() => props.onCopyLink()}
                icon={<CopyIcon class="size-4" />}
              >
                <span>{t('routinesUi.copyLink')}</span>
              </CopyButton>
            </div>
          </div>
          <p class="text-ink-muted">
            <Show
              when={props.template}
              fallback={t('routinesUi.peopleYouShareWithCanActivateTheir')}
            >
              {(template) =>
                t('routinesUi.activeForPrivate', {
                  count: template().active_count,
                })
              }
            </Show>
          </p>
        </div>
      </ShareCard>
    </ShareDialogFrame>
  );
}
