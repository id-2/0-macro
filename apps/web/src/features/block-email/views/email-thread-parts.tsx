import { AskMacroButton } from '@app/features/chat/ChatWithAgentButton';
import { selectSavableThreadMessages } from '@app/features/email-message/core/email-kb-capture';
import { saveEmailThreadToKb } from '@app/features/email-message/email-kb-capture-adapter';
import type { EmailThreadListNavigation } from '@app/features/email-thread/context/email-thread-context';
import { useEmailThreadState } from '@app/features/email-thread/context/email-thread-state-context';
import { t } from '@app/lib/i18n';
import type { BlockTool } from '@components/app/block-tool';
import { HeaderActionButton } from '@components/app/HeaderActionButton';
import { HeaderActionGroup } from '@components/app/HeaderActionGroup';
import { SidePanel } from '@components/app/side-panel';
import { ListNavigationButtons } from '@components/app/split-layout/components/SplitHeader';
import { TOKENS } from '@core/hotkey/tokens';
import { fireAndForget } from '@core/util/fireAndForget';
import ArrowCounterClockwiseIcon from '@icon/system/regular/arrow-counter-clockwise.svg';
import BookOpenIcon from '@icon/system/regular/book-open.svg';
import CheckCircleIcon from '@icon/system/regular/check-circle.svg';
import EnvelopeDotIcon from '@icon/system/regular/envelope-dot.svg';
import EnvelopeOpenIcon from '@icon/system/regular/envelope-open.svg';
import TaskIcon from '@icon/system/regular/list-checks.svg';
import { ButtonGroup } from '@ui';
import { type JSX, Show } from 'solid-js';
import type {
  EmailThreadControlState,
  EmailThreadMenuActions,
} from '../component/useEmailThreadTools';

/** The desktop title menu, in menu order. */
export function emailThreadMenu(actions: EmailThreadMenuActions): BlockTool[] {
  return [
    actions.markDone,
    actions.markNotDone,
    actions.markUnread,
    actions.markRead,
    actions.askMacro,
    actions.draftReply,
    actions.createTask,
    actions.createEvent,
    actions.share,
    actions.excludeFromCrm,
    actions.moveToFolder,
    actions.saveToKb,
    actions.labels,
    actions.downloadEml,
    actions.trash,
    actions.senderToSignal,
    actions.senderToNoise,
    actions.blockSender,
  ];
}

function EmailThreadControls(props: EmailThreadControlState) {
  return (
    <>
      {props.reminder}
      {/* Match the title menu's action glyph. */}
      <Show when={props.isOwnThread}>
        <ButtonGroup.Button
          variant="ghost"
          aria-label={
            props.isUnread
              ? t('emailThread.actionMarkRead')
              : t('emailThread.actionMarkUnread')
          }
          tooltip={{
            content: props.isUnread
              ? t('emailThread.actionMarkRead')
              : t('emailThread.actionMarkUnread'),
            hotkey: props.isUnread
              ? TOKENS.entity.action.markRead
              : TOKENS.entity.action.markUnread,
          }}
          size="icon-md"
          onClick={props.onToggleUnread}
          // Keep focus (and the hotkey scope cmd-K reads) in the thread
          // content: focusing the header would hide its commands.
          onMouseDown={(e) => e.preventDefault()}
        >
          <Show
            when={props.isUnread}
            fallback={<EnvelopeDotIcon class="size-4" />}
          >
            <EnvelopeOpenIcon class="size-4" />
          </Show>
        </ButtonGroup.Button>
      </Show>
      <Show when={props.isOwnThread && props.canToggleDone}>
        <ButtonGroup.Button
          variant="ghost"
          aria-label={
            props.isDone
              ? t('emailThread.actionMarkNotDone')
              : t('emailThread.actionMarkDone')
          }
          tooltip={{
            content: props.isDone
              ? t('emailThread.actionMarkNotDone')
              : t('emailThread.actionMarkDone'),
            hotkey: props.isDone
              ? TOKENS.entity.action.markNotDone
              : TOKENS.entity.action.markDone,
          }}
          size="icon-md"
          onClick={props.onToggleDone}
          // Same focus-preservation as the read-state toggle above.
          onMouseDown={(e) => e.preventDefault()}
        >
          <Show
            when={props.isDone}
            fallback={<CheckCircleIcon class="size-4" />}
          >
            <ArrowCounterClockwiseIcon class="size-4" />
          </Show>
        </ButtonGroup.Button>
      </Show>
    </>
  );
}

export function EmailThreadControlGroups(props: {
  controls: EmailThreadControlState;
  navigation?: EmailThreadListNavigation;
}) {
  return (
    <div class="flex items-center gap-2">
      <HeaderActionGroup label={t('emailThread.emailActions')} size="md">
        <EmailThreadControls {...props.controls} />
      </HeaderActionGroup>
      <Show when={props.navigation}>
        {(navigation) => (
          <HeaderActionGroup label={t('emailThread.itemNavigation')} size="md">
            <ListNavigationButtons
              navigation={navigation()}
              size="md"
              class="gap-0"
            />
          </HeaderActionGroup>
        )}
      </Show>
    </div>
  );
}

/** The same desktop action groups in Mail and inline thread previews. */
export function EmailThreadHeaderActions(props: {
  controls?: JSX.Element;
  share?: JSX.Element;
}) {
  return (
    <div class="ml-auto flex shrink-0 items-center gap-2">
      {props.controls}
      <SidePanel.HeaderActionsOutlet />
      <Show when={props.share}>
        <HeaderActionGroup label={t('emailThread.sharing')} size="md">
          {props.share}
        </HeaderActionGroup>
      </Show>
      <SidePanel.Toggle size="md" />
    </div>
  );
}

/** Ask Macro and Create task, shown before Share in a desktop thread header. */
export function EmailThreadActions(props: {
  title: string;
  onCreateTask: () => void;
}) {
  const context = useEmailThreadState();

  return (
    <SidePanel.HeaderActions>
      <HeaderActionGroup label={t('emailThread.actions')} size="md">
        <Show when={context.thread()?.db_id}>
          {(id) => (
            <AskMacroButton
              grouped
              size="icon-md"
              entity={{ type: 'email', id: id(), name: props.title }}
            />
          )}
        </Show>
        <Show when={context.thread()?.db_id}>
          <HeaderActionButton
            grouped
            size="icon-md"
            tooltip={t('emailThread.createTask')}
            label={t('emailThread.createTask')}
            onClick={props.onCreateTask}
            icon={<TaskIcon class="size-3.5 shrink-0 pointer-events-none" />}
          />
        </Show>
        <Show
          when={
            (context.thread()
              ? selectSavableThreadMessages(context.thread()!.messages).length
              : 0) > 0
          }
        >
          <HeaderActionButton
            grouped
            size="icon-md"
            tooltip={t('entityActions.saveToKb')}
            label={t('entityActions.saveToKb')}
            onClick={() => {
              const thread = context.thread();
              if (!thread) return;
              fireAndForget(
                saveEmailThreadToKb({
                  threadId: thread.db_id,
                  title: props.title,
                  messages: thread.messages,
                }),
                'email-thread-header-save-to-kb'
              );
            }}
            icon={
              <BookOpenIcon class="size-3.5 shrink-0 pointer-events-none" />
            }
          />
        </Show>
      </HeaderActionGroup>
    </SidePanel.HeaderActions>
  );
}
