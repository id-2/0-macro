import { t } from '@app/lib/i18n';
import type { NotificationType } from '@core/types';
import { GITHUB_EVENT_TYPES } from '@notifications/github-event-types';
import { match } from 'ts-pattern';
import type { Notification } from '../types/notification';

/**
 * Whether the notification type is one of the GitHub PR event types, whose
 * sender is always presented as the GitHub identity.
 * @internal
 */
export function isGithubNotificationType(type: NotificationType): boolean {
  return (GITHUB_EVENT_TYPES as readonly string[]).includes(type);
}

/**
 * Gets unique sender IDs from a notification stack
 * @internal
 */
export function getUniqueSenderIds(notifications: Notification[]): string[] {
  const senderIds = new Set<string>();
  for (const notification of notifications) {
    if (notification.sender_id) {
      senderIds.add(notification.sender_id);
    }
  }
  return Array.from(senderIds);
}

/**
 * The GitHub login of the user who triggered a GitHub PR notification, carried
 * in the notification metadata. GitHub notifications always name the sender by
 * this login — never by the linked Macro user's name — even when the actor is
 * a Macro user and the notification has a `sender_id`.
 * @internal
 */
export function getGithubSenderLogin(
  notification: Notification
): string | undefined {
  const metadata = notification.notification_metadata;
  const content = (metadata as { content?: unknown }).content;
  if (
    content &&
    typeof content === 'object' &&
    'senderGithubLogin' in content
  ) {
    const login = (content as { senderGithubLogin?: string | null })
      .senderGithubLogin;
    return login ?? undefined;
  }
  return undefined;
}

/**
 * The GitHub avatar for the sender of a GitHub PR notification. Prefers the
 * avatar URL captured from the webhook, falling back to the login-derived
 * GitHub avatar endpoint.
 * @internal
 */
export function getGithubSenderAvatarUrl(
  notification: Notification
): string | undefined {
  const metadata = notification.notification_metadata;
  const content = (metadata as { content?: unknown }).content;
  if (
    content &&
    typeof content === 'object' &&
    'senderGithubAvatarUrl' in content
  ) {
    const url = (content as { senderGithubAvatarUrl?: string | null })
      .senderGithubAvatarUrl;
    if (url) return url;
  }

  const login = getGithubSenderLogin(notification);
  return login
    ? `https://github.com/${encodeURIComponent(login)}.png?size=80`
    : undefined;
}

/**
 * Gets unique GitHub sender logins from a notification stack, preserving order.
 * @internal
 */
export function getUniqueGithubLogins(notifications: Notification[]): string[] {
  const logins = new Set<string>();
  for (const notification of notifications) {
    const login = getGithubSenderLogin(notification);
    if (login) {
      logins.add(login);
    }
  }
  return Array.from(logins);
}

/**
 * Gets the action verb for a notification type
 * @internal
 */
export function getActionVerb(type: NotificationType): string {
  return (
    match(type)
      .with('channel_mention', () => t('notificationText.mentionedYou'))
      .with('document_mention', () => t('notificationText.sharedWithYou'))
      .with('mentioned_in_document_comment', () =>
        t('notificationText.mentionedInComment')
      )
      .with('replied_to_document_comment_thread', () =>
        t('notificationText.repliedToComment')
      )
      .with('initiative_discussion', () => t('notificationText.commented'))
      .with('entity_access_requested', () =>
        t('notificationText.requestedAccess')
      )
      .with('entity_access_granted', () => t('notificationText.grantedAccess'))
      .with('runtime_access_removed', () => t('notificationText.removedAccess'))
      .with('commented_on_document', 'crm_discussion', () =>
        t('notificationText.commented')
      )
      .with('channel_message_reply', () => t('notificationText.replied'))
      .with('channel_message_send', 'external_chat_message', () =>
        t('notificationText.sentMessage')
      )
      .with('channel_message_reaction', () =>
        t('notificationText.reactedToYourMessage')
      )
      .with('ai_response', () => t('notificationText.aiResponded'))
      .with('new_email', () => t('notificationText.sentEmail'))
      .with('channel_invite', () => t('notificationText.invitedYou'))
      .with('channel_access_requested', () => t('notificationText.askedToJoin'))
      .with('invite_to_team', () => t('notificationText.invitedYou'))
      .with('team_member_joined', () => t('notificationText.joined'))
      .with('task_assigned', () => t('notificationText.assignedYou'))
      .with('github_pr_status_changed', () =>
        t('notificationText.updatedPullRequest')
      )
      .with('github_pr_check_run', () => t('notificationText.completedCheck'))
      .with('github_review_requested', () =>
        t('notificationText.requestedReview')
      )
      .with('github_pr_comment', () =>
        t('notificationText.commentedOnPullRequest')
      )
      .with('github_pr_mention', () =>
        t('notificationText.mentionedOnPullRequest')
      )
      .with('github_pr_review', () => t('notificationText.reviewedPullRequest'))
      .with('call_started', () => t('notificationText.startedCall'))
      // Reads as a standalone phrase, not an actor's action — nobody sent it.
      .with('reminder', () => t('notificationText.reminderVerb'))
      .with('calendar_event_reminder', () =>
        t('notificationText.upcomingEventVerb')
      )
      .with('calendar_event_join_request', () =>
        t('notificationText.askedToJoin')
      )
      .with('password_access_requested', () =>
        t('notificationText.requestedAccess')
      )
      .with('inbox_reauth_required', () =>
        t('notificationText.needsReconnection')
      )
      .with('crm_email_sharing_changed', () => t('notificationText.changed'))
      .with('agent_session_settled', () => t('notificationText.runFinished'))
      .with('agent_session_waiting_for_input', () =>
        t('notificationText.needsAnswer')
      )
      .with('agent_session_mentioned', () => t('notificationText.mentionedYou'))
      .with('routine_run_finished', () => t('notificationText.routineRan'))
      .with('agent_sign_in_expiry', () => t('notificationText.needsSignIn'))
      .with('computer_setup', () => t('notificationText.finishedSetup'))
      .with('ping', () => t('notificationText.pinged'))
      .with('account_manager_notice', () =>
        t('notificationText.accountManagerClaimed')
      )
      .exhaustive(() => t('notificationText.updated'))
  );
}

/**
 * How many of a notification type there are: "3 replies".
 * @internal
 */
export function countOfType(type: NotificationType, count: number): string {
  return match(type)
    .with('channel_message_reply', 'replied_to_document_comment_thread', () =>
      t('notificationText.countReplies', { count })
    )
    .with('channel_message_send', 'external_chat_message', () =>
      t('notificationText.countMessages', { count })
    )
    .with('channel_message_reaction', () =>
      t('notificationText.countReactions', { count })
    )
    .with('ai_response', () => t('notificationText.countResponses', { count }))
    .with(
      'channel_mention',
      'mentioned_in_document_comment',
      'github_pr_mention',
      'agent_session_mentioned',
      () => t('notificationText.countMentions', { count })
    )
    .with('document_mention', () =>
      t('notificationText.countDocuments', { count })
    )
    .with(
      'initiative_discussion',
      'commented_on_document',
      'crm_discussion',
      'github_pr_comment',
      () => t('notificationText.countComments', { count })
    )
    .with('entity_access_requested', 'password_access_requested', () =>
      t('notificationText.countAccessRequests', { count })
    )
    .with('entity_access_granted', () =>
      t('notificationText.countAccessGrants', { count })
    )
    .with('runtime_access_removed', () =>
      t('notificationText.countAccessRemovals', { count })
    )
    .with('new_email', () => t('notificationText.countEmails', { count }))
    .with('channel_invite', 'invite_to_team', () =>
      t('notificationText.countInvites', { count })
    )
    .with('channel_access_requested', 'calendar_event_join_request', () =>
      t('notificationText.countJoinRequests', { count })
    )
    .with('task_assigned', () => t('notificationText.countTasks', { count }))
    .with('github_pr_status_changed', () =>
      t('notificationText.countPullRequests', { count })
    )
    .with('github_pr_check_run', () =>
      t('notificationText.countChecks', { count })
    )
    .with('github_review_requested', () =>
      t('notificationText.countReviewRequests', { count })
    )
    .with('github_pr_review', () =>
      t('notificationText.countReviews', { count })
    )
    .with('call_started', () => t('notificationText.countCalls', { count }))
    .with('reminder', () => t('notificationText.countReminders', { count }))
    .with('calendar_event_reminder', () =>
      t('notificationText.countEvents', { count })
    )
    .with('inbox_reauth_required', () =>
      t('notificationText.countInboxes', { count })
    )
    .with('team_member_joined', () =>
      t('notificationText.countTeamJoins', { count })
    )
    .with('crm_email_sharing_changed', () =>
      t('notificationText.countSharingChanges', { count })
    )
    .with('agent_session_settled', () =>
      t('notificationText.countAgentRuns', { count })
    )
    .with('agent_session_waiting_for_input', () =>
      t('notificationText.countQuestions', { count })
    )
    .with('routine_run_finished', () =>
      t('notificationText.countRoutineRuns', { count })
    )
    .with('agent_sign_in_expiry', () =>
      t('notificationText.countSignIns', { count })
    )
    .with('computer_setup', () => t('notificationText.countSetups', { count }))
    .with('ping', () => t('notificationText.countPings', { count }))
    .with('account_manager_notice', () =>
      t('notificationText.countAccountManagerNotices', { count })
    )
    .exhaustive(() => t('notificationText.countNotifications', { count }));
}

/** "3 replies from Sam and Noor", or "by" for documents they shared. */
export function countFrom(
  type: NotificationType,
  count: number,
  names: string
): string {
  const things = countOfType(type, count);
  return type === 'document_mention'
    ? t('notificationText.stackBy', { things, names })
    : t('notificationText.stackFrom', { things, names });
}
