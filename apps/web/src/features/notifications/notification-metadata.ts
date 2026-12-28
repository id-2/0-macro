import { emailSharingStoppedByAdminBody } from '@app/features/crm/email-sharing-notice';
import { providerIdentity } from '@app/features/external-chat/providers/identity';
import { t } from '@app/lib/i18n';
import { isNamedForPeople } from '@channel/group-chat-name';
import { AGENT_TURN_FAILED_REPLY } from '@core/agent-session/turn-failed-reply';
import { stripLeadingReplyTargetMarkdown } from '@rox-one/lexical-core';
import type {
  AccountManagerNoticeStage,
  AgentProvider,
} from '@service-notification/generated/schemas';
import { format } from 'date-fns';
import { match, P } from 'ts-pattern';
import { isEntityDiscussionEvent } from './entity-discussion';
import { GITHUB_EVENT_TYPES } from './github-event-types';
import { teamJoinMethod } from './team-member-joined';
import type { UnifiedNotification } from './types';

// Helper functions for derived notification data

/** "Scout has stopped.", as the notification service words its body. */
export function stoppedAgentsText(
  agents: readonly { name: string }[],
  runtimeName: string
): string {
  const [first, second, ...rest] = agents.map((agent) => agent.name);
  if (!first)
    return t('notificationText.agentsStoppedOn', { runtime: runtimeName });
  if (!second) return t('notificationText.agentStopped', { first });
  if (rest.length === 0)
    return t('notificationText.agentsStoppedTwo', { first, second });
  return t('notificationText.agentsStoppedMore', {
    first,
    count: rest.length + 1,
  });
}

/**
 * A message's markdown without the quotes it opens with. A reply carries a
 * quote of each message it answers, ahead of its own words, and the message
 * shows them above those words.
 */
export function withoutReplyQuotes(markdown: string): string {
  let rest = markdown;
  for (;;) {
    const next = stripLeadingReplyTargetMarkdown(rest);
    if (next === rest) return rest;
    rest = next;
  }
}

/**
 * A channel message's preview: its own words, without the quote of the message
 * it answers, which the message shows above them. A message of only
 * attachments is "Sent an attachment".
 */
export function channelMessagePreview(content: {
  messageContent?: string;
  hasAttachments?: boolean;
}): string {
  const text = withoutReplyQuotes(content.messageContent ?? '').trim();
  if (!text && content.hasAttachments)
    return t('notificationText.attachmentOnly');
  return text;
}

/**
 * What a reaction did, as Slack's Activity words it: "Reacted 👍 to: …".
 * The reaction leads, so it is never cut off behind the message. A message
 * with no text of its own (only attachments) is "your message".
 */
export function reactionText(content: {
  emoji: string;
  messageContent: string;
}): string {
  const text = withoutReplyQuotes(content.messageContent).trim();
  const { emoji } = content;
  if (!text) return t('notificationText.reactedToMessage', { emoji });
  return t('notificationText.reactedTo', { emoji, text });
}

/** What an account manager notice says the agent did, after its name. */
export function accountManagerNoticeAction(
  stage: AccountManagerNoticeStage
): string {
  return match(stage)
    .with('approved', () => t('notificationText.accountManagerApproved'))
    .with('claimed', () => t('notificationText.accountManagerClaimed'))
    .with('first_used', () => t('notificationText.accountManagerFirstUsed'))
    .exhaustive(() => t('notificationText.accountManagerClaimed'));
}

/**
 * A finished routine run's body, as the notification service words it. A run
 * refused for a disconnected app names the apps to reconnect.
 */
export function routineRunText(content: {
  outcome: 'succeeded' | 'failed';
  appsToConnect?: readonly string[];
}): string {
  if (content.outcome !== 'failed')
    return t('notificationText.routineRunFinished');
  const apps = content.appsToConnect ?? [];
  const last = apps.at(-1);
  if (!last) return t('notificationText.routineRunFailed');
  const rest = apps.slice(0, -1);
  return t('notificationText.routineNeedsApps', {
    count: apps.length,
    apps: rest.length
      ? t('notificationText.listTwo', { first: rest.join(', '), second: last })
      : last,
  });
}

/**
 * How an agent's run ended, from the reason the harness reports. Every run
 * leaves its session ready for another message, so this says nothing about
 * the session's status. A reason this build doesn't know reads as an end.
 */
export type AgentRunOutcome =
  | 'finished'
  | 'failed'
  | 'cancelled'
  | 'limited'
  | 'refused';

export function agentRunOutcome(n: UnifiedNotification): AgentRunOutcome {
  const meta = n.notification_metadata;
  if (meta.tag !== 'agent_session_settled') return 'finished';
  return match<string, AgentRunOutcome>(meta.content.stopReason)
    .with('error', () => 'failed')
    .with('cancelled', () => 'cancelled')
    .with('max_tokens', 'max_turn_requests', () => 'limited')
    .with('refusal', () => 'refused')
    .otherwise(() => 'finished');
}

/** "stopped with an error", or "… in" when its session's name follows. */
export function agentRunVerb(
  outcome: AgentRunOutcome,
  { withPlace = false }: { withPlace?: boolean } = {}
): string {
  return match(outcome)
    .with('finished', () =>
      withPlace
        ? t('notificationText.runFinishedIn')
        : t('notificationText.runFinished')
    )
    .with('failed', () =>
      withPlace
        ? t('notificationText.runFailedIn')
        : t('notificationText.runFailed')
    )
    .with('cancelled', () =>
      withPlace
        ? t('notificationText.runCancelledIn')
        : t('notificationText.runCancelled')
    )
    .with('limited', () =>
      withPlace
        ? t('notificationText.runLimitedIn')
        : t('notificationText.runLimited')
    )
    .with('refused', () =>
      withPlace
        ? t('notificationText.runRefusedIn')
        : t('notificationText.runRefused')
    )
    .exhaustive();
}

/**
 * What an agent's run left to read: its last words. A failed run's are the
 * runtime's fixed English reply, or nothing, so they become what to do next.
 */
function agentRunText(n: UnifiedNotification, excerpt: string | undefined) {
  if (agentRunOutcome(n) !== 'failed') return excerpt;
  const said = excerpt?.replace(AGENT_TURN_FAILED_REPLY, '').trim();
  const hint = t('notificationText.runFailedHint');
  return said ? `${said} ${hint}` : hint;
}

/** A verb without the preposition that leads to its place. */
export const withoutPlacePreposition = (action: string) =>
  action.replace(/ (in|on|to|в|к)$/, '');

export function getNotificationAction(n: UnifiedNotification): string {
  return (
    match(n.notification_metadata.tag)
      .with('channel_mention', () => t('notificationText.mentionedYouIn'))
      .with('document_mention', () => {
        const meta = n.notification_metadata;
        if (
          meta.tag === 'document_mention' &&
          meta.content.subType?.type === 'task'
        ) {
          return t('notificationText.sentTask');
        }

        return t('notificationText.sentDocument');
      })
      .with('mentioned_in_document_comment', () =>
        t('notificationText.mentionedInCommentOn')
      )
      .with('replied_to_document_comment_thread', () =>
        t('notificationText.repliedToCommentOn')
      )
      .with('entity_access_requested', () => {
        // A runtime has one role to ask for: being a user of it.
        if (n.entity_type === 'harness')
          return t('notificationText.requestedToUse');
        const meta = n.notification_metadata;
        if (meta.tag !== 'entity_access_requested')
          return t('notificationText.requestedAccessTo');
        return match(meta.content.accessLevel)
          .with('view', () => t('notificationText.requestedViewAccessTo'))
          .with('comment', () => t('notificationText.requestedCommentAccessTo'))
          .with('edit', () => t('notificationText.requestedEditAccessTo'))
          .exhaustive(() => t('notificationText.requestedAccessTo'));
      })
      .with('entity_access_granted', () => {
        const meta = n.notification_metadata;
        if (meta.tag !== 'entity_access_granted')
          return t('notificationText.grantedAccess');
        return match(meta.content.accessLevel)
          .with('view', () => t('notificationText.grantedViewAccessTo'))
          .with('comment', () => t('notificationText.grantedCommentAccessTo'))
          .with('edit', () => t('notificationText.grantedEditAccessTo'))
          .exhaustive(() => t('notificationText.grantedAccess'));
      })
      .with('commented_on_document', () => t('notificationText.commentedOn'))
      .with(P.union('initiative_discussion', 'crm_discussion'), () => {
        const meta = n.notification_metadata;
        if (!isEntityDiscussionEvent(meta))
          return t('notificationText.commentedOn');
        return meta.content.reason === 'mention'
          ? t('notificationText.mentionedInCommentOn')
          : meta.content.reason === 'reply'
            ? t('notificationText.repliedToCommentOn')
            : t('notificationText.commentedOn');
      })
      .with('channel_message_send', () => t('notificationText.sentMessageIn'))
      .with('channel_message_reaction', () => t('notificationText.reactedIn'))
      .with('ai_response', () => t('notificationText.aiResponded'))
      .with('channel_message_reply', () => t('notificationText.repliedIn'))
      .with('call_started', () => t('notificationText.startedCall'))
      .with('channel_invite', () => t('notificationText.invitedYouTo'))
      .with('channel_access_requested', () => t('notificationText.askedToJoin'))
      .with('new_email', () => t('notificationText.sentNewEmail'))
      .with('external_chat_message', () => {
        const meta = n.notification_metadata;
        if (n.sender_id || meta.tag !== 'external_chat_message')
          return t('notificationText.sentMessageIn');
        return t('notificationText.providerMessageIn', {
          provider: providerIdentity(meta.content.provider).label,
        });
      })
      .with('invite_to_team', () => t('notificationText.invitedYouTo'))
      .with('team_member_joined', () => t('notificationText.joined'))
      .with('task_assigned', () => t('notificationText.assignedYouTask'))
      // Self-set, so there is no actor — the sentence reads "Reminder about X"
      // rather than "<someone> reminded you about X".
      .with('reminder', () => t('notificationText.reminder'))
      // Same shape: no actor, reads "Upcoming event · <event title>".
      .with('calendar_event_reminder', () =>
        t('notificationText.upcomingEvent')
      )
      .with('calendar_event_join_request', () =>
        t('notificationText.askedToJoin')
      )
      .with('password_access_requested', () =>
        t('notificationText.requestedAccessTo')
      )
      .with('github_pr_status_changed', () =>
        t('notificationText.updatedPullRequest')
      )
      .with('github_pr_check_run', () => {
        const meta = n.notification_metadata;
        if (
          meta.tag === 'github_pr_check_run' &&
          meta.content.state === 'failed'
        ) {
          return t('notificationText.failedCheckOn');
        }

        return t('notificationText.completedCheckOn');
      })
      .with('github_review_requested', () =>
        t('notificationText.reviewRequestedOn')
      )
      .with('github_pr_comment', () => t('notificationText.commentedOn'))
      .with('github_pr_mention', () => t('notificationText.mentionedYouIn'))
      .with('github_pr_review', () => t('notificationText.reviewed'))
      .with('inbox_reauth_required', () =>
        t('notificationText.needsReconnection')
      )
      .with('crm_email_sharing_changed', () => t('notificationText.changed'))
      // The bot is the actor: "<bot> finished <session>".
      .with('agent_session_settled', () =>
        agentRunVerb(agentRunOutcome(n), { withPlace: true })
      )
      .with('agent_session_waiting_for_input', () =>
        t('notificationText.needsAnswerIn')
      )
      .with('agent_session_mentioned', () =>
        t('notificationText.mentionedYouIn')
      )
      // The routine is the actor: "<routine> failed".
      .with('routine_run_finished', () =>
        routineRunFailed(n)
          ? t('notificationText.routineFailed')
          : t('notificationText.routineFinished')
      )
      // The computer is the actor: "<computer> Claude sign-in expired".
      .with('agent_sign_in_expiry', () => {
        const meta = n.notification_metadata;
        if (meta.tag !== 'agent_sign_in_expiry')
          return t('notificationText.needsSignIn');
        const agent = agentDisplayName(meta.content.agent);
        return match(meta.content.stage)
          .with('expires_soon', () =>
            t('notificationText.signInExpiresSoon', { agent })
          )
          .with('expires_today', () =>
            t('notificationText.signInExpiresToday', { agent })
          )
          .with('expired', () => t('notificationText.signInExpired', { agent }))
          .exhaustive(() => t('notificationText.signInExpiresSoon', { agent }));
      })
      .with('ping', () => t('notificationText.pinged'))
      // The agent is the actor: "<agent> now has access to your account".
      .with('account_manager_notice', () => {
        const meta = n.notification_metadata;
        if (meta.tag !== 'account_manager_notice') {
          return t('notificationText.accountManagerClaimed');
        }
        return accountManagerNoticeAction(meta.content.stage);
      })
      .with('runtime_access_removed', () =>
        t('notificationText.removedAccessTo')
      )
      // The computer, or the agent teammate it runs, is the actor:
      // "<computer> is ready", "<agent> couldn't be set up".
      .with('computer_setup', () => {
        const meta = n.notification_metadata;
        if (meta.tag !== 'computer_setup') return t('notificationText.isReady');
        if (meta.content.outcome.kind !== 'failed')
          return t('notificationText.isReady');
        return meta.content.agent
          ? t('notificationText.agentSetupFailed')
          : t('notificationText.computerSetupFailed');
      })
      .exhaustive(() => t('notificationText.notified'))
  );
}

export function getNotificationTargetName(
  n: UnifiedNotification
): string | undefined {
  const m = n.notification_metadata;
  return (
    match(m)
      .with({ tag: 'channel_invite' }, (m) => m.content.channelName)
      .with({ tag: 'channel_access_requested' }, (m) => m.content.channelName)
      .with({ tag: 'document_mention' }, (m) => m.content.documentName)
      .with(
        { tag: 'mentioned_in_document_comment' },
        (m) => m.content.documentName
      )
      .with(
        { tag: 'replied_to_document_comment_thread' },
        (m) => m.content.documentName
      )
      .with({ tag: 'initiative_discussion' }, (m) => m.content.projectName)
      .with(
        { tag: P.union('entity_access_requested', 'entity_access_granted') },
        (m) => m.content.entityName
      )
      .with({ tag: 'commented_on_document' }, (m) => m.content.documentName)
      .with({ tag: 'crm_discussion' }, (m) => m.content.recordName)
      .with({ tag: 'invite_to_team' }, (m) => m.content.teamName)
      .with({ tag: 'team_member_joined' }, (m) => m.content.teamName)
      .with({ tag: 'task_assigned' }, (m) => m.content.taskName ?? undefined)
      .with(
        { tag: P.union(...GITHUB_EVENT_TYPES) },
        (m) => `${m.content.owner}/${m.content.repo}#${m.content.number}`
      )
      .with(
        {
          tag: P.union(
            'channel_mention',
            'channel_message_send',
            'channel_message_reaction',
            'channel_message_reply'
          ),
        },
        (m) => m.content.channelName || undefined
      )
      .with({ tag: 'ai_response' }, () => undefined)
      .with({ tag: 'call_started' }, (m) => m.content.channel_name ?? undefined)
      .with({ tag: 'new_email' }, () => undefined)
      .with({ tag: 'external_chat_message' }, (m) => m.content.chatName)
      // The reminder's entity name is resolved from the notification's entity,
      // not carried in the metadata.
      .with({ tag: 'reminder' }, () => undefined)
      .with(
        {
          tag: P.union(
            'calendar_event_reminder',
            'calendar_event_join_request'
          ),
        },
        (m) => m.content.title || t('notificationText.untitledEvent')
      )
      .with({ tag: 'password_access_requested' }, (m) => m.content.itemName)
      .with({ tag: 'inbox_reauth_required' }, () => undefined)
      .with({ tag: 'crm_email_sharing_changed' }, () => undefined)
      .with({ tag: 'routine_run_finished' }, () => undefined)
      .with({ tag: 'agent_sign_in_expiry' }, () => undefined)
      .with({ tag: 'computer_setup' }, () => undefined)
      .with({ tag: 'ping' }, () => undefined)
      .with({ tag: 'account_manager_notice' }, () => undefined)
      .with(
        {
          tag: P.union(
            'agent_session_settled',
            'agent_session_waiting_for_input',
            'agent_session_mentioned'
          ),
        },
        (m) => m.content.sessionName
      )
      .with({ tag: 'runtime_access_removed' }, (m) => m.content.runtimeName)
      .exhaustive(() => undefined)
  );
}

/**
 * The name of the channel a notification opens, as the notification names it,
 * for the channel's title until its directory record loads. Only a name
 * someone chose counts: a direct message's, or an unnamed group's (a private
 * channel, or one whose kind the notification doesn't say, named as a list of
 * people), is named for the sender, the reader among them, while the reader
 * sees it named after the others. A call names its channel for the reader.
 */
export function getNotificationChannelName(
  n: UnifiedNotification
): string | undefined {
  const m = n.notification_metadata;
  return match(m)
    .with(
      {
        tag: P.union(
          'channel_mention',
          'channel_message_send',
          'channel_message_reaction',
          'channel_message_reply',
          'document_mention',
          'channel_access_requested'
        ),
      },
      (m) =>
        match(m.content.channelType)
          .with('directMessage', () => undefined)
          .with('private', () => chosenName(m.content.channelName))
          .with('public', 'team', () => m.content.channelName || undefined)
          .exhaustive(() => chosenName(m.content.channelName))
    )
    .with({ tag: 'channel_invite' }, (m) =>
      m.content.isDirectMessage ? undefined : chosenName(m.content.channelName)
    )
    .with({ tag: 'call_started' }, (m) => m.content.channel_name || undefined)
    .with({ tag: 'ping' }, (m) =>
      n.entity_type === 'channel' ? chosenName(m.content.entityName) : undefined
    )
    .otherwise(() => undefined);
}

const chosenName = (name: string | null | undefined) =>
  name && !isNamedForPeople(name) ? name : undefined;

export function getNotificationContent(
  n: UnifiedNotification
): string | undefined {
  const m = n.notification_metadata;
  return (
    match(m)
      .with(
        {
          tag: P.union(
            'channel_mention',
            'channel_message_send',
            'channel_message_reply'
          ),
        },
        (m) => channelMessagePreview(m.content)
      )
      .with({ tag: 'channel_message_reaction' }, (m) => reactionText(m.content))
      .with({ tag: 'ai_response' }, (m) => m.content.summary)
      .with({ tag: 'call_started' }, () => undefined)
      .with({ tag: 'document_mention' }, (m) => m.content.documentName)
      .with({ tag: 'mentioned_in_document_comment' }, (m) => m.content.text)
      .with(
        { tag: 'replied_to_document_comment_thread' },
        (m) => m.content.text
      )
      .with({ tag: 'initiative_discussion' }, (m) => m.content.text)
      .with(
        { tag: P.union('entity_access_requested', 'entity_access_granted') },
        () => undefined
      )
      .with({ tag: 'commented_on_document' }, (m) => m.content.text)
      .with({ tag: 'crm_discussion' }, (m) => m.content.text)
      .with({ tag: 'new_email' }, (m) => m.content.subject)
      .with({ tag: 'external_chat_message' }, (m) =>
        t('notificationText.providerMessage', {
          provider: providerIdentity(m.content.provider).label,
        })
      )
      .with({ tag: 'task_assigned' }, (m) => m.content.taskName ?? undefined)
      .with(
        { tag: P.union('github_pr_status_changed', 'github_review_requested') },
        (m) => m.content.title || m.content.displayName
      )
      .with(
        { tag: 'github_pr_check_run' },
        (m) => m.content.checkName || m.content.title || m.content.displayName
      )
      .with(
        { tag: 'github_pr_comment' },
        (m) =>
          m.content.commentSnippet || m.content.title || m.content.displayName
      )
      .with(
        { tag: 'github_pr_mention' },
        (m) => m.content.textSnippet || m.content.title || m.content.displayName
      )
      .with(
        { tag: 'github_pr_review' },
        (m) =>
          m.content.reviewSnippet || m.content.title || m.content.displayName
      )
      .with({ tag: 'channel_invite' }, () => undefined)
      .with({ tag: 'channel_access_requested' }, () => undefined)
      .with({ tag: 'invite_to_team' }, () => undefined)
      .with({ tag: 'team_member_joined' }, ({ content }) =>
        teamJoinMethod(content)
      )
      // The description the user wrote is the whole point of a reminder.
      .with({ tag: 'reminder' }, (m) => m.content.description)
      .with({ tag: 'calendar_event_reminder' }, (m) =>
        formatCalendarReminderTime(m.content)
      )
      .with({ tag: 'calendar_event_join_request' }, () => undefined)
      .with({ tag: 'password_access_requested' }, () => undefined)
      .with({ tag: 'inbox_reauth_required' }, (m) => m.content.emailAddress)
      // Names no company or person the recipient may not see: their rules,
      // and for admins the Trash, show the rest.
      .with({ tag: 'crm_email_sharing_changed' }, (m) =>
        match(m.content.reason)
          .with('contacts_merged', () => t('crm.emailSharingChangedPeopleBody'))
          .with('stopped_by_admin', () =>
            emailSharingStoppedByAdminBody(
              m.content.trashedCompanies ?? 0,
              m.content.trashedContacts ?? 0
            )
          )
          .with('companies_merged', () => t('crm.emailSharingChangedBody'))
          .exhaustive(() => t('crm.emailSharingChangedBody'))
      )
      .with({ tag: 'agent_session_settled' }, (m) =>
        agentRunText(n, m.content.excerpt ?? undefined)
      )
      .with(
        { tag: 'agent_session_waiting_for_input' },
        (m) => m.content.question
      )
      .with({ tag: 'agent_session_mentioned' }, () => undefined)
      .with({ tag: 'routine_run_finished' }, (m) => routineRunText(m.content))
      .with({ tag: 'agent_sign_in_expiry' }, (m) => {
        const agent = agentDisplayName(m.content.agent);
        return match(m.content.stage)
          .with('expires_soon', () =>
            t('notificationText.signInExpiresSoonBody', { agent })
          )
          .with('expires_today', () =>
            t('notificationText.signInExpiresTodayBody', { agent })
          )
          .with('expired', () =>
            t('notificationText.signInExpiredBody', { agent })
          )
          .exhaustive(() =>
            t('notificationText.signInExpiresSoonBody', { agent })
          );
      })
      .with(
        { tag: 'account_manager_notice' },
        () => 'Review or revoke it in Settings → Account Managers.'
      )
      .with({ tag: 'ping' }, (m) => m.content.body)
      .with({ tag: 'runtime_access_removed' }, (m) =>
        stoppedAgentsText(m.content.agents, m.content.runtimeName)
      )
      // An agent teammate's: what to do with the agent, not its computer.
      .with({ tag: 'computer_setup', content: { agent: P.nonNullable } }, (m) =>
        match(m.content.outcome)
          .with({ kind: 'ready' }, () =>
            t('teamAgents.readyNoticeBody', { name: m.content.agent.name })
          )
          .with(
            { kind: 'failed' },
            ({ failureReason }) =>
              `${failureReason} ${t('teamAgents.failedNoticeBody', { name: m.content.agent.name })}`
          )
          .exhaustive()
      )
      .with({ tag: 'computer_setup' }, (m) =>
        match(m.content.outcome)
          .with({ kind: 'ready' }, () =>
            t('notificationText.computerReadyBody')
          )
          .with({ kind: 'failed' }, ({ failureReason }) =>
            t('notificationText.computerFailedBody', { reason: failureReason })
          )
          .exhaustive()
      )
      .exhaustive(() => undefined)
  );
}

/**
 * Renders the occurrence's time in the viewer's zone: "2:30 PM – 3:00 PM"
 * for timed events, "All day" otherwise. Kept in the viewer's zone — a
 * reminder is read where the user is, not where the event was created.
 */
export function formatCalendarReminderTime(content: {
  startsAt?: string | null;
  endsAt?: string | null;
  startDate?: string | null;
}): string | undefined {
  if (!content.startsAt) {
    return content.startDate ? t('notificationText.allDay') : undefined;
  }
  const start = format(new Date(content.startsAt), 'p');
  if (!content.endsAt) return start;
  return `${start} – ${format(new Date(content.endsAt), 'p')}`;
}

export function shouldShowNotificationTarget(n: UnifiedNotification): boolean {
  const m = n.notification_metadata;
  return (
    match(m)
      .with(
        { tag: 'channel_mention' },
        (m) => m.content.channelType !== 'directMessage'
      )
      .with(
        { tag: 'channel_message_send' },
        (m) => m.content.channelType !== 'directMessage'
      )
      .with(
        { tag: 'channel_message_reaction' },
        (m) => m.content.channelType !== 'directMessage'
      )
      .with(
        { tag: 'channel_message_reply' },
        (m) => m.content.channelType !== 'directMessage'
      )
      .with({ tag: 'ai_response' }, () => false)
      .with({ tag: 'call_started' }, () => true)
      .with({ tag: 'new_email' }, () => false)
      .with({ tag: 'external_chat_message' }, () => true)
      .with({ tag: 'task_assigned' }, () => true)
      .with({ tag: P.union(...GITHUB_EVENT_TYPES) }, () => true)
      .with({ tag: 'document_mention' }, () => true)
      .with({ tag: 'mentioned_in_document_comment' }, () => true)
      .with({ tag: 'replied_to_document_comment_thread' }, () => true)
      .with({ tag: 'initiative_discussion' }, () => true)
      .with(
        { tag: P.union('entity_access_requested', 'entity_access_granted') },
        () => true
      )
      .with({ tag: 'commented_on_document' }, () => true)
      .with({ tag: 'crm_discussion' }, () => true)
      .with({ tag: 'channel_invite' }, () => true)
      .with({ tag: 'channel_access_requested' }, () => true)
      .with(
        { tag: P.union('invite_to_team', 'team_member_joined') },
        () => true
      )
      // Shown so "Reminder" reads as being about something; a standalone
      // reminder resolves to no target name and renders without one anyway.
      .with({ tag: 'reminder' }, () => true)
      .with({ tag: 'calendar_event_reminder' }, () => true)
      .with({ tag: 'calendar_event_join_request' }, () => true)
      .with({ tag: 'password_access_requested' }, () => true)
      .with({ tag: 'inbox_reauth_required' }, () => false)
      .with({ tag: 'crm_email_sharing_changed' }, () => false)
      .with({ tag: 'routine_run_finished' }, () => false)
      .with({ tag: 'agent_sign_in_expiry' }, () => false)
      .with({ tag: 'computer_setup' }, () => false)
      .with({ tag: 'account_manager_notice' }, () => false)
      .with({ tag: 'ping' }, () => false)
      .with({ tag: 'runtime_access_removed' }, () => true)
      .with(
        {
          tag: P.union(
            'agent_session_settled',
            'agent_session_waiting_for_input',
            'agent_session_mentioned'
          ),
        },
        () => true
      )
      .exhaustive(() => true)
  );
}

/** The agent's name as people see it, e.g. "Claude". */
function agentDisplayName(agent: AgentProvider): string {
  return match(agent)
    .with('claude', () => 'Claude')
    .exhaustive();
}

/**
 * Who pinged: "<sender> pinged you", where the sender is the agent or person
 * who sent it. A ping people send themselves from a script has no sender.
 */
export function pingedBy(sender: string | undefined): string {
  return sender
    ? t('notificationText.pingedYou', { sender })
    : t('notificationText.pingedYourself');
}

/**
 * What a ping is about, as its row names it: a channel as its messages do,
 * anything else by its own name. A DM names the other person.
 */
export function pingPlace(entity: {
  type: string;
  name: string;
  channelType?: string;
}): string {
  return entity.type === 'channel' &&
    (entity.channelType === 'public' || entity.channelType === 'team')
    ? `#${entity.name}`
    : entity.name;
}

function routineRunFailed(n: UnifiedNotification): boolean {
  const meta = n.notification_metadata;
  return (
    meta.tag === 'routine_run_finished' && meta.content.outcome === 'failed'
  );
}
