import {
  getMeetingPath,
  getMeetingUrl,
} from '@app/features/channel/Call/call-link';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { writeClipboardData } from '@core/util/dataTransfer';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  useCancelMeetingMutation,
  useMeetingsQuery,
} from '@queries/call/meetings';
import { useNavigate } from '@solidjs/router';
import { Button, Dialog, Panel, Skeleton } from '@ui';
import { createSignal, Match, Switch } from 'solid-js';
import { type ManagedMeeting, MeetingList } from './components/meeting-list';

/** App composition for managing reusable call links. Scheduling stays in Calendar. */
export function ManageMeetingsDialog(props: { onClose: () => void }) {
  const meetings = useMeetingsQuery();
  const cancel = useCancelMeetingMutation();
  const navigate = useNavigate();
  const [confirmId, setConfirmId] = createSignal<string>();
  const list = (): ManagedMeeting[] =>
    meetings.isSuccess
      ? meetings.data.map((meeting) => ({
          id: meeting.id,
          title: meeting.title,
          url: getMeetingUrl(meeting.shareToken),
          shareToken: meeting.shareToken,
          active: Boolean(meeting.callId),
        }))
      : [];

  const copy = async (meeting: ManagedMeeting) => {
    if (await writeClipboardData({ 'text/plain': meeting.url })) return true;
    toast.failure(t('meetings.linkCopyFailed'));
    return false;
  };

  const revoke = async (id: string) => {
    try {
      await cancel.mutateAsync(id);
      setConfirmId(undefined);
    } catch {
      toast.failure(t('meetings.revokeFailed'));
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && props.onClose()}
      position="center"
      class="w-140 max-w-[calc(100vw-2rem)]"
    >
      <Panel depth={2} class="rounded-xl">
        <Panel.Header class="px-6">
          <Dialog.Title class="text-sm font-semibold text-ink">
            {t('meetings.yourLinks')}
          </Dialog.Title>
        </Panel.Header>
        <Panel.Body class="px-6 pb-6">
          <Dialog.Description class="text-sm text-ink-muted mb-2">
            {t('meetings.linksExplained')}
          </Dialog.Description>
          <div class="max-h-[60vh] overflow-y-auto">
            <Switch>
              <Match when={meetings.isPending}>
                <Skeleton.List
                  label={t('meetings.loadingLinks')}
                  variant="entity"
                  count={3}
                />
              </Match>
              <Match when={meetings.isError}>
                <p class="py-4 text-sm text-ink-muted">
                  {t('meetings.linksFailed')}
                </p>
                <Button
                  variant="secondary"
                  onClick={() => fireAndForget(meetings.refetch(), 'meetings')}
                >
                  {t('meetings.tryAgain')}
                </Button>
              </Match>
              <Match when={list().length === 0}>
                <p class="py-8 text-sm text-ink-muted">
                  {t('meetings.noLinks')}
                </p>
              </Match>
              <Match when={list().length > 0}>
                <MeetingList
                  meetings={list()}
                  confirmId={confirmId()}
                  revokingId={cancel.isPending ? cancel.variables : undefined}
                  onCopy={copy}
                  onJoin={(meeting) => {
                    props.onClose();
                    navigate(getMeetingPath(meeting.shareToken));
                  }}
                  onRequestRevoke={setConfirmId}
                  onRevoke={(id) => fireAndForget(revoke(id), 'meetings')}
                />
              </Match>
            </Switch>
          </div>
          <div class="flex justify-end pt-4">
            <Button variant="secondary" onClick={props.onClose}>
              {t('meetings.done')}
            </Button>
          </div>
        </Panel.Body>
      </Panel>
    </Dialog>
  );
}
