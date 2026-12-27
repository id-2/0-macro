import { ViewSidebar } from '@app/components/view-shell';
import { AdditiveSlot } from '@app/lib/extension-host/views/extension-slot';
import { interfaceLanguage } from '@app/lib/i18n';
import { t } from '@app/lib/i18n';
import { cn, pressHandlers } from '@ui';
import { children, type JSX, Show } from 'solid-js';
import {
  type ConversationState,
  conversationStateLabel,
} from '../core/conversation-state';

/** Shared row geometry; the host supplies the Home icon or Agents status. */
export function AgentSessionRow(props: {
  id: string;
  /** The row button's id, for a list that points at its focused row. */
  domId?: string;
  title: string;
  kind: 'chat' | 'code';
  state: ConversationState;
  leading: JSX.Element;
  trailing?: JSX.Element;
  /** Shown at the row's end on hover, above the row's own button. */
  hoverAction?: JSX.Element;
  timestamp: string;
  unread?: boolean;
  failed?: boolean;
  active?: boolean;
  /** The list's keyboard focus, which is not DOM focus. */
  focused?: boolean;
  /** When true, hides the leading icon slot to save horizontal space. */
  hideLeading?: boolean;
  children?: JSX.Element;
  onOpen?: (event: MouseEvent) => void;
}) {
  const metadata = children(() => props.children);
  // A closed <Show> resolves to an empty slot, not to no child, so count only
  // what renders: otherwise a row with nothing under its title is drawn two
  // lines tall with a blank second line.
  const hasMetadata = () =>
    metadata
      .toArray()
      .some((node) => node != null && node !== false && node !== '');
  const hoverAction = children(() => props.hoverAction);
  return (
    <ViewSidebar.Item
      as="div"
      active={props.active}
      class={cn(
        'group/agent-session relative text-ink',
        props.focused && !props.active && 'not-touch:bg-hover',
        hasMetadata() && 'h-auto min-h-12 items-start py-1.5 touch:h-auto',
        props.hideLeading && 'pl-3'
      )}
      data-agent-session-row={props.id}
      data-kind={props.kind}
      data-session-state={props.state}
    >
      <button
        id={props.domId}
        type="button"
        class="absolute inset-0 rounded-lg outline-none focus-visible:outline-2 focus-visible:outline-accent"
        aria-label={props.title}
        aria-description={[
          props.failed
            ? interfaceLanguage() === 'en'
              ? 'Last turn failed'
              : 'Последний ход завершился ошибкой'
            : conversationStateLabel(props.state),
          props.unread
            ? interfaceLanguage() === 'en'
              ? 'Unread'
              : 'Непрочитано'
            : undefined,
        ]
          .filter(Boolean)
          .join(' · ')}
        aria-current={props.active ? 'page' : undefined}
        {...pressHandlers((event) => props.onOpen?.(event))}
      />
      <Show when={!props.hideLeading}>
        <ViewSidebar.Icon class="pointer-events-none relative text-ink-muted">
          {props.leading}
        </ViewSidebar.Icon>
      </Show>
      <span class="pointer-events-none relative min-w-0 flex-1">
        <span class="flex min-w-0 items-center gap-2">
          <span class="min-w-0 flex-1 truncate">{props.title}</span>
          <span class="shrink-0 text-xs text-ink-extra-muted tabular-nums">
            {props.timestamp}
          </span>
          {props.trailing}
          <AdditiveSlot
            slot="entity-row-badge"
            objectType="agent-session"
            props={{
              target: {
                type: 'agent-session',
                id: props.id,
                title: props.title,
              },
            }}
          />
          <AdditiveSlot
            slot="session-row-status"
            props={{ sessionId: props.id, state: props.state }}
          />
        </span>
        {metadata()}
      </span>
      <Show when={hoverAction()}>
        <span class="relative hidden shrink-0 group-hover/agent-session:flex">
          {hoverAction()}
        </span>
      </Show>
      <span class="relative hidden shrink-0 empty:hidden group-hover/agent-session:flex">
        <AdditiveSlot
          slot="session-row-action"
          props={{ sessionId: props.id, state: props.state }}
        />
      </span>
    </ViewSidebar.Item>
  );
}

/** One dot combines turn failure, activity, and unread state. */
export function AgentSessionStatusIndicator(props: {
  state: ConversationState;
  unread?: boolean;
  failed?: boolean;
}) {
  return (
    <Show
      when={
        props.state === 'starting' ||
        props.state === 'working' ||
        props.state === 'waiting' ||
        props.failed ||
        props.unread
      }
    >
      <span
        data-agent-status-indicator
<<<<<<< HEAD
        aria-label={
          props.unread
            ? interfaceLanguage() === 'en'
              ? 'Unread'
              : 'Непрочитано'
            : undefined
        }
||||||| 969dd62ca1
        aria-label={props.unread ? 'Unread' : undefined}
=======
        aria-label={props.unread ? t('agentsView.statusUnread') : undefined}
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
        class={cn(
          'size-1.5 shrink-0 rounded-full',
          props.failed && 'bg-failure',
          !props.failed &&
            (props.state === 'waiting' ? 'bg-warning' : 'bg-accent'),
          !props.failed &&
            (props.state === 'starting' || props.state === 'working') &&
            'motion-safe:animate-pulse'
        )}
      />
    </Show>
  );
}
