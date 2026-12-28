import { t } from '@app/lib/i18n';
import XIcon from '@icon/system/regular/x.svg';
import { Button, Dialog, type ManagedDialogProps } from '@ui';
import { useBriefSetup } from './use-brief-setup';
import { BriefView } from './views/brief-view';

/** The brief as a window over the current page. */
export function DailyBriefWindow(props: ManagedDialogProps) {
  const setup = useBriefSetup(() => props.onOpenChange(false));
  return (
    <Dialog
      open={props.open}
      onOpenChange={props.onOpenChange}
      position="center"
      layout="flex"
      animate
      class="w-full max-w-[min(48rem,calc(100vw-16px))]"
    >
      <div
        data-testid="brief-window"
        class="max-h-[85dvh] min-h-0 overflow-y-auto overscroll-contain px-3 py-4 sm:px-4"
      >
        <BriefView
          {...setup}
          heading={(date) => (
            <Dialog.Title class="text-lg font-semibold text-ink">
              {t('dailyBrief.titleFor', { date })}
            </Dialog.Title>
          )}
          headerEnd={
            <Dialog.CloseButton
              as={Button}
              variant="ghost"
              size="icon-sm"
              aria-label={t('dailyBrief.close')}
            >
              <XIcon class="size-4" />
            </Dialog.CloseButton>
          }
        />
      </div>
    </Dialog>
  );
}
