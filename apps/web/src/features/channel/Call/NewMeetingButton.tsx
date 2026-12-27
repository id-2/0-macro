import { ViewCreateButton } from '@app/components/view-shell/ViewCreateButton';
import { ManageMeetingsDialog } from '@app/features/meetings/manage-meetings-dialog';
import { t } from '@app/lib/i18n';
import CaretDownIcon from '@icon/system/regular/caret-down.svg';
import PhoneIcon from '@icon/system/regular/phone.svg';
import UsersIcon from '@icon/system/regular/users.svg';
import VideoCameraIcon from '@icon/system/regular/video-camera.svg';
import { Dropdown } from '@ui';
import { createSignal, Show } from 'solid-js';

type NewMeetingActions = {
  presentation?: 'sidebar' | 'toolbar';
  /** Opens the recipient picker for a channel or direct-message call. */
  onChannelCall: () => void;
  /** Opens instant call setup; only offered when quick calls are enabled. */
  onInstantCall: () => void;
};

export function NewMeetingButton(props: NewMeetingActions) {
  return (
    <NewMeetingMenu
      onChannelCall={props.onChannelCall}
      onInstantCall={props.onInstantCall}
      presentation={props.presentation}
    />
  );
}

/** Names an action and says whether it calls anyone right away. */
function ItemText(props: { label: string; hint: string }) {
  return (
    <span class="flex min-w-0 flex-col gap-0.5 whitespace-normal py-0.5">
      <span>{props.label}</span>
      <span class="text-xs text-ink-muted">{props.hint}</span>
    </span>
  );
}

function NewMeetingMenu(props: NewMeetingActions) {
  const [managing, setManaging] = createSignal(false);
  return (
    <>
      <Dropdown
        placement={
          props.presentation === 'sidebar' ? 'bottom-start' : 'bottom-end'
        }
        modal={false}
      >
        <Show
          when={props.presentation}
          fallback={
            <Dropdown.Trigger
              aria-label={t('channelUi.newCall')}
              tooltip={t('channelUi.newCall')}
              variant="primary"
              size="sm"
              class="gap-1.5 px-2"
            >
              <VideoCameraIcon class="size-3.5" />
              <span>{t('channelUi.newCall')}</span>
              <CaretDownIcon class="size-3" />
            </Dropdown.Trigger>
          }
        >
          <Dropdown.Trigger
            as={ViewCreateButton}
            presentation={props.presentation}
            aria-label={t('meetings.newCall')}
            menu
          />
        </Show>
        <Dropdown.Content
          class="w-80 max-w-[calc(100vw-2rem)]"
          blockingBackdrop
        >
          <Dropdown.Group>
            <Dropdown.Item closeOnSelect onSelect={props.onInstantCall}>
              <PhoneIcon class="size-4 shrink-0" />
              <ItemText
                label={t('channelUi.startInstantCall')}
                hint={t('meetings.instantHint')}
              />
            </Dropdown.Item>
            <Dropdown.Item closeOnSelect onSelect={props.onChannelCall}>
              <UsersIcon class="size-4 shrink-0" />
              <ItemText
                label={t('channelUi.callChannelOrContact')}
                hint={t('meetings.channelHint')}
              />
            </Dropdown.Item>
            <Dropdown.Item closeOnSelect onSelect={() => setManaging(true)}>
              <VideoCameraIcon class="size-4 shrink-0" />
              <ItemText
                label={t('channelUi.manageCallLinks')}
                hint={t('meetings.manageHint')}
              />
            </Dropdown.Item>
          </Dropdown.Group>
        </Dropdown.Content>
      </Dropdown>
      <Show when={managing()}>
        <ManageMeetingsDialog onClose={() => setManaging(false)} />
      </Show>
    </>
  );
}
