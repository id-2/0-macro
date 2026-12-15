import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { useNavigate } from '@solidjs/router';
import { Button } from '@ui';
import { createSignal, onMount, Show } from 'solid-js';
import { useAcceptCalendarShareByTokenMutation } from './queries';

export function CalendarShareAcceptPage(props: { token: string }) {
  const navigate = useNavigate();
  const acceptMutation = useAcceptCalendarShareByTokenMutation();
  const [errorMessage, setErrorMessage] = createSignal<string | null>(null);

  onMount(() => {
    acceptMutation.mutate(props.token, {
      onSuccess: (share) => {
        toast.success(
          t('calendar.shareAddedToRoxToast', { name: share.calendarName })
        );
        navigate('/calendar/week', { replace: true });
      },
      onError: (err) => {
        setErrorMessage(
          err instanceof Error && err.message
            ? err.message
            : t('calendar.shareInviteInvalid')
        );
      },
    });
  });

  return (
    <div class="flex h-full min-h-[60vh] items-center justify-center p-6">
      <div class="max-w-md rounded-2xl border border-edge bg-surface p-6 text-center">
        <Show
          when={errorMessage()}
          fallback={
            <p class="text-sm text-ink-muted">
              {t('calendar.shareAcceptingInvite')}
            </p>
          }
        >
          {(msg) => (
            <div class="flex flex-col items-center gap-4">
              <h2 class="text-base font-semibold text-ink">
                {t('calendar.shareInviteInvalidTitle')}
              </h2>
              <p class="text-sm text-ink-muted">{msg()}</p>
              <Button
                type="button"
                variant="primary"
                onClick={() => navigate('/calendar/week', { replace: true })}
              >
                {t('calendar.backToCalendar')}
              </Button>
            </div>
          )}
        </Show>
      </div>
    </div>
  );
}
