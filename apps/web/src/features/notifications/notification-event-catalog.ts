import { t } from '@app/lib/i18n';

/**
 * Event types the notification service lets a user disable.
 * Keep this list aligned with `BLOCKABLE_NOTIFICATIONS` in
 * `services/notification_service/src/api/user_notification.rs`.
 * `email-digest-notification` and `whatsapp-mobile-notification` are
 * delivery controls, not inbox events.
 */

export const EMAIL_DIGEST_NOTIFICATION_TYPE =
  'email-digest-notification' as const;

/**
 * Turned off, WhatsApp messages stop pushing to the Macro mobile app. Desktop
 * notifications and the Inbox are unchanged. Matches the backend's
 * `MobilePushPreference::WhatsappMobileNotification`.
 */
export const WHATSAPP_MOBILE_NOTIFICATION_TYPE =
  'whatsapp-mobile-notification' as const;

export type NotificationEventGroupId =
  | 'channels'
  | 'projects'
  | 'documents'
  | 'sharing'
  | 'team'
  | 'crm'
  | 'tasks'
  | 'calendar'
  | 'passwords'
  | 'email'
  | 'ai'
  | 'github';

export type NotificationEventDefinition = {
  type: string;
  label: string;
  description: string;
  /** Shown only with `enable-macro-computers-v2` on. */
  macroComputers?: true;
};

export type NotificationEventGroup = {
  id: NotificationEventGroupId;
  label: string;
  /** Where settings search scrolls; stays the same in every language. */
  target: string;
  events: readonly NotificationEventDefinition[];
};

/**
 * Agent pings: notifications written with `macro.notifications.send`.
 * `account_manager_notice` is left out of these groups on purpose: telling a
 * person an agent got access to their account is a security notice, which
 * can't be turned off.
 */
export const AGENT_PINGS_EVENT_TYPE = 'ping';

export const NOTIFICATION_EVENT_GROUPS: readonly NotificationEventGroup[] = [
  {
    id: 'sharing',
    target: 'Sharing',
    get label() {
      return t('settingsNotifications.groupSharing');
    },
    events: [
      {
        type: 'entity_access_requested',
        get label() {
          return t('settingsNotifications.permissionRequests');
        },
        get description() {
          return t('settingsNotifications.permissionRequestsDescription');
        },
      },
      {
        type: 'entity_access_granted',
        get label() {
          return t('settingsNotifications.accessGranted');
        },
        get description() {
          return t('settingsNotifications.accessGrantedDescription');
        },
      },
    ],
  },
  {
    id: 'team',
    target: 'Team',
    get label() {
      return t('settingsNotifications.groupTeam');
    },
    events: [
      {
        type: 'team_member_joined',
        get label() {
          return t('settingsNotifications.memberJoins');
        },
        get description() {
          return t('settingsNotifications.memberJoinsDescription');
        },
      },
    ],
  },
  {
    id: 'channels',
    target: 'Channels',
    get label() {
      return t('settingsNotifications.groupChannels');
    },
    events: [
      {
        type: 'channel_message_send',
        get label() {
          return t('settingsNotifications.newMessages');
        },
        get description() {
          return t('settingsNotifications.newMessagesDescription');
        },
      },
      {
        type: 'channel_mention',
        get label() {
          return t('settingsNotifications.mentions');
        },
        get description() {
          return t('settingsNotifications.mentionsDescription');
        },
      },
      {
        type: 'channel_message_reply',
        get label() {
          return t('settingsNotifications.threadReplies');
        },
        get description() {
          return t('settingsNotifications.threadRepliesDescription');
        },
      },
      {
        type: 'channel_message_reaction',
        get label() {
          return t('settingsNotifications.reactions');
        },
        get description() {
          return t('settingsNotifications.reactionsDescription');
        },
      },
      {
        type: 'channel_access_requested',
        get label() {
          return t('settingsNotifications.joinRequests');
        },
        get description() {
          return t('settingsNotifications.channelJoinDescription');
        },
      },
    ],
  },
  {
    id: 'documents',
    target: 'Documents',
    get label() {
      return t('settingsNotifications.groupDocuments');
    },
    events: [
      {
        type: 'document_mention',
        get label() {
          return t('settingsNotifications.documentMentions');
        },
        get description() {
          return t('settingsNotifications.documentMentionsDescription');
        },
      },
      {
        type: 'mentioned_in_document_comment',
        get label() {
          return t('settingsNotifications.commentMentions');
        },
        get description() {
          return t('settingsNotifications.commentMentionsDescription');
        },
      },
      {
        type: 'replied_to_document_comment_thread',
        get label() {
          return t('settingsNotifications.commentReplies');
        },
        get description() {
          return t('settingsNotifications.commentRepliesDescription');
        },
      },
      {
        type: 'commented_on_document',
        get label() {
          return t('settingsNotifications.newComments');
        },
        get description() {
          return t('settingsNotifications.newCommentsDescription');
        },
      },
    ],
  },
  {
    id: 'projects',
    target: 'Projects',
    get label() {
      return t('settingsNotifications.groupProjects');
    },
    events: [
      {
        type: 'initiative_discussion',
        get label() {
          return t('settingsNotifications.discussion');
        },
        get description() {
          return t('settingsNotifications.projectDiscussionDescription');
        },
      },
    ],
  },
  {
    id: 'crm',
    target: 'Companies & contacts',
    get label() {
      return t('settingsNotifications.groupCrm');
    },
    events: [
      {
        type: 'crm_discussion',
        get label() {
          return t('settingsNotifications.discussion');
        },
        get description() {
          return t('settingsNotifications.crmDiscussionDescription');
        },
      },
    ],
  },
  {
    id: 'tasks',
    target: 'Tasks',
    get label() {
      return t('settingsNotifications.groupTasks');
    },
    events: [
      {
        type: 'task_assigned',
        get label() {
          return t('settingsNotifications.assignments');
        },
        get description() {
          return t('settingsNotifications.assignmentsDescription');
        },
      },
    ],
  },
  {
    id: 'calendar',
    target: 'Calendar',
    get label() {
      return t('settingsNotifications.groupCalendar');
    },
    events: [
      {
        type: 'calendar_event_reminder',
        get label() {
          return t('settingsNotifications.eventReminders');
        },
        get description() {
          return t('settingsNotifications.eventRemindersDescription');
        },
      },
      {
        type: 'calendar_event_join_request',
        get label() {
          return t('settingsNotifications.joinRequests');
        },
        get description() {
          return t('settingsNotifications.eventJoinDescription');
        },
      },
    ],
  },
  {
    id: 'passwords',
    target: 'Passwords',
    get label() {
      return t('settingsNotifications.groupPasswords');
    },
    events: [
      {
        type: 'password_access_requested',
        get label() {
          return t('settingsNotifications.agentAccess');
        },
        get description() {
          return t('settingsNotifications.agentAccessDescription');
        },
      },
    ],
  },
  {
    id: 'email',
    target: 'Email',
    get label() {
      return t('settingsNotifications.groupEmail');
    },
    events: [
      {
        type: 'new_email',
        get label() {
          return t('settingsNotifications.newEmail');
        },
        get description() {
          return t('settingsNotifications.newEmailDescription');
        },
      },
    ],
  },
  {
    id: 'ai',
    target: 'AI',
    get label() {
      return t('settingsNotifications.groupAi');
    },
    events: [
      {
        type: 'ai_response',
        get label() {
          return t('settingsNotifications.aiReplies');
        },
        get description() {
          return t('settingsNotifications.aiRepliesDescription');
        },
      },
      {
        type: 'agent_session_settled',
        get label() {
          return t('settingsNotifications.agentFinished');
        },
        get description() {
          return t('settingsNotifications.agentFinishedDescription');
        },
      },
      {
        type: 'agent_session_waiting_for_input',
        get label() {
          return t('settingsNotifications.agentNeedsAnswer');
        },
        get description() {
          return t('settingsNotifications.agentNeedsAnswerDescription');
        },
      },
      {
        type: 'agent_session_mentioned',
        get label() {
          return t('settingsNotifications.agentMentions');
        },
        get description() {
          return t('settingsNotifications.agentMentionsDescription');
        },
      },
      {
        type: 'routine_run_finished',
        get label() {
          return t('settingsNotifications.routineRuns');
        },
        get description() {
          return t('settingsNotifications.routineRunsDescription');
        },
      },
      {
        type: 'agent_sign_in_expiry',
        get label() {
          return t('settingsNotifications.computerSignIns');
        },
        get description() {
          return t('settingsNotifications.computerSignInsDescription');
        },
        macroComputers: true,
      },
      {
        type: 'computer_setup',
        get label() {
          return t('settingsNotifications.computerSetup');
        },
        get description() {
          return t('settingsNotifications.computerSetupDescription');
        },
        macroComputers: true,
      },
      {
        type: AGENT_PINGS_EVENT_TYPE,
        get label() {
          return t('settingsNotifications.agentPings');
        },
        get description() {
          return t('settingsNotifications.agentPingsDescription');
        },
      },
    ],
  },
  {
    id: 'github',
    target: 'GitHub',
    label: 'GitHub',
    events: [
      {
        type: 'github_pr_status_changed',
        get label() {
          return t('settingsNotifications.prStatus');
        },
        get description() {
          return t('settingsNotifications.prStatusDescription');
        },
      },
      {
        type: 'github_review_requested',
        get label() {
          return t('settingsNotifications.reviewRequested');
        },
        get description() {
          return t('settingsNotifications.reviewRequestedDescription');
        },
      },
      {
        type: 'github_pr_comment',
        get label() {
          return t('settingsNotifications.prComments');
        },
        get description() {
          return t('settingsNotifications.prCommentsDescription');
        },
      },
      {
        type: 'github_pr_mention',
        get label() {
          return t('settingsNotifications.prMentions');
        },
        get description() {
          return t('settingsNotifications.prMentionsDescription');
        },
      },
      {
        type: 'github_pr_review',
        get label() {
          return t('settingsNotifications.prReviews');
        },
        get description() {
          return t('settingsNotifications.prReviewsDescription');
        },
      },
    ],
  },
];

/**
 * The events of `group` a person can set. Agent pings are left out while
 * `enable-agent-notifications` is off for them, and Macro computer events
 * while `enable-macro-computers` is.
 */
export function listedNotificationEvents(
  group: NotificationEventGroup,
  options: { agentNotifications: boolean; macroComputers: boolean }
): readonly NotificationEventDefinition[] {
  return group.events.filter(
    (event) =>
      (options.agentNotifications || event.type !== AGENT_PINGS_EVENT_TYPE) &&
      (options.macroComputers || !event.macroComputers)
  );
}

export const BLOCKABLE_NOTIFICATION_EVENT_TYPES: readonly string[] =
  NOTIFICATION_EVENT_GROUPS.flatMap((group) =>
    group.events.map((event) => event.type)
  );

export const MUTED_ENTITY_TYPE_LABELS: Record<string, () => string> = {
  calendar_event: () => t('settingsNotifications.typeCalendarEvent'),
  call: () => t('settingsNotifications.typeCall'),
  channel: () => t('settingsNotifications.typeChannel'),
  channel_message: () => t('settingsNotifications.typeThread'),
  chat: () => t('settingsNotifications.typeChat'),
  document: () => t('settingsNotifications.typeDocument'),
  email: () => t('settingsNotifications.groupEmail'),
  email_thread: () => t('settingsNotifications.groupEmail'),
  foreign: () => 'GitHub',
  foreign_entity: () => 'GitHub',
  project: () => t('settingsNotifications.typeFolder'),
  initiative: () => t('settingsNotifications.typeProject'),
  crm_company: () => t('settingsNotifications.typeCompany'),
  crm_contact: () => t('settingsNotifications.typeContact'),
  reminder: () => t('settingsNotifications.typeReminder'),
  team: () => t('settingsNotifications.groupTeam'),
};

export function mutedEntityTypeLabel(itemType: string): string {
  return MUTED_ENTITY_TYPE_LABELS[itemType]?.() ?? itemType.replace(/_/g, ' ');
}
